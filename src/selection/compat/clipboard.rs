//! A single short transaction after the user chooses an action. The backup is
//! opaque, in memory only. Old content is never a source of translation text.
use super::*;
use std::ptr::{null, null_mut};
use windows_sys::{
    w,
    Win32::{
        Graphics::Gdi::{CopyEnhMetaFileW, DeleteEnhMetaFile, DeleteObject},
        System::{DataExchange::*, Memory::*, Ole::*},
    },
};

const MAX_BACKUP: usize = 32 * 1024 * 1024;
const MAX_TEXT: usize = 6000;

struct Window(HWND);
impl Window {
    unsafe fn new() -> Option<Self> {
        // Use a real owner on the worker thread when restoring the clipboard.
        let hwnd = CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        );
        (!hwnd.is_null()).then_some(Self(hwnd))
    }
    unsafe fn open(&self) -> Option<Open<'_>> {
        if OpenClipboard(self.0) != 0 {
            Some(Open { owner: self })
        } else {
            None
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
struct Open<'a> {
    owner: &'a Window,
}
impl Drop for Open<'_> {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

struct Item(u16, HANDLE);
impl Drop for Item {
    fn drop(&mut self) {
        if self.1.is_null() {
            return;
        }
        unsafe {
            match self.0 {
                CF_ENHMETAFILE => {
                    DeleteEnhMetaFile(self.1);
                }
                CF_PALETTE => {
                    DeleteObject(self.1);
                }
                _ => {
                    GlobalFree(self.1);
                }
            }
        }
    }
}

impl Open<'_> {
    unsafe fn snapshot(&self) -> Option<Vec<Item>> {
        let mut saved = Vec::new();
        let mut left = MAX_BACKUP;
        let mut fmt = 0;
        let count = CountClipboardFormats();
        if !(0..=96).contains(&count) {
            return None;
        }
        for _ in 0..count {
            fmt = EnumClipboardFormats(fmt);
            let key = u16::try_from(fmt).ok()?;
            // Windows synthesizes these aliases. Never replay private handles,
            // metafile-pict structures or pointers to an old OLE data object.
            match key {
                CF_TEXT | CF_OEMTEXT if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) != 0 => {
                    continue
                }
                CF_BITMAP if IsClipboardFormatAvailable(CF_DIB as u32) != 0 => continue,
                CF_METAFILEPICT if IsClipboardFormatAvailable(CF_ENHMETAFILE as u32) != 0 => {
                    continue
                }
                CF_UNICODETEXT | CF_LOCALE | CF_DIB | CF_DIBV5 | CF_HDROP | CF_PALETTE
                | CF_ENHMETAFILE => (),
                0xc000..=u16::MAX => {
                    let mut name = [0u16; 256];
                    let n = GetClipboardFormatNameW(fmt, name.as_mut_ptr(), 256);
                    if n <= 0 {
                        return None;
                    }
                    let kind = String::from_utf16_lossy(&name[..n as usize]);
                    if matches!(
                        kind.as_str(),
                        "DataObject" | "Ole Private Data" | "Ole Source"
                    ) {
                        continue;
                    }
                    if matches!(
                        kind.as_str(),
                        "FileContents"
                            | "Embed Source"
                            | "Link Source"
                            | "ObjectLink"
                            | "OwnerLink"
                    ) {
                        return None;
                    }
                }
                _ => return None,
            }
            let h = GetClipboardData(fmt);
            if h.is_null() {
                return None;
            }
            let copy = match key {
                CF_ENHMETAFILE => CopyEnhMetaFileW(h, null()),
                _ => {
                    if key != CF_PALETTE {
                        let bytes = GlobalSize(h);
                        if bytes == 0 {
                            return None;
                        }
                        left = left.checked_sub(bytes)?;
                    }
                    OleDuplicateData(h, key, GMEM_MOVEABLE)
                }
            };
            if copy.is_null() {
                return None;
            }
            saved.push(Item(key, copy));
        }
        (count == 0 || !saved.is_empty()).then_some(saved)
    }

    unsafe fn text(&self) -> Option<String> {
        let h = GetClipboardData(CF_UNICODETEXT as u32);
        if h.is_null() {
            return None;
        }
        let words = (GlobalSize(h) / 2).min(2 * MAX_TEXT + 1);
        if words == 0 {
            return None;
        }
        let ptr = GlobalLock(h).cast::<u16>();
        if ptr.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(ptr, words);
        let text = data
            .iter()
            .position(|&x| x == 0)
            .and_then(|n| String::from_utf16(&data[..n]).ok());
        GlobalUnlock(h);
        let text = text?;
        let text = text.trim();
        (!text.is_empty() && text.chars().count() <= MAX_TEXT).then(|| text.to_owned())
    }

    unsafe fn restore(&self, mut saved: Vec<Item>) -> bool {
        if GetOpenClipboardWindow() != self.owner.0 || EmptyClipboard() == 0 {
            return false;
        }
        let mut ok = true;
        for item in &mut saved {
            if !SetClipboardData(item.0 as u32, item.1).is_null() {
                item.1 = null_mut(); // ownership passed to Windows
            } else {
                ok = false;
            }
        }
        ok
    }
}

pub(super) struct Backup {
    window: Window,
    saved: Vec<Item>,
    sequence: u32,
}
#[derive(Debug, PartialEq)]
enum Origin {
    Same,
    Review,
    Unrelated,
}
fn origin(source: Source, owner: u32, valid: bool) -> Origin {
    if owner != 0 && (owner == source.process || owner == source.focus_process) {
        Origin::Same
    } else if owner == 0 && valid {
        Origin::Review
    } else {
        Origin::Unrelated
    }
}

impl Backup {
    pub(super) unsafe fn prepare() -> Option<Self> {
        let window = Window::new()?;
        let until = Instant::now() + Duration::from_millis(90);
        let open = loop {
            if let Some(open) = window.open() {
                break open;
            }
            if Instant::now() >= until {
                return None;
            }
            thread::sleep(Duration::from_millis(6));
        };
        let saved = open.snapshot()?;
        let sequence = GetClipboardSequenceNumber();
        drop(open);
        (sequence != 0).then_some(Self {
            window,
            saved,
            sequence,
        })
    }
    pub(super) unsafe fn unchanged(&self) -> bool {
        GetClipboardSequenceNumber() == self.sequence
    }
    pub(super) unsafe fn receive(self, source: Source, valid: impl Fn() -> bool) -> CopyResult {
        // WPS may publish formats in stages. Let a slow copy finish, but
        // return immediately on text and never send a second Copy.
        let wps = source.host == Host::Wps;
        let until = Instant::now() + Duration::from_millis(if wps { 1500 } else { 550 });
        let mut released = false;
        loop {
            // A physical copy can begin before a delayed clipboard update.
            // Stop even if it originates from the exact same WPS process.
            let copying =
                || GetAsyncKeyState(VK_C as i32) < 0 || GetAsyncKeyState(VK_INSERT as i32) < 0;
            if !copying() {
                released = true;
            } else if released {
                return CopyResult::Cancelled;
            }
            if !self.unchanged() {
                if let Some(open) = self.window.open() {
                    let owner = GetClipboardOwner();
                    let writer = pid(owner);
                    if !owner.is_null() && writer == 0 {
                        return CopyResult::Cancelled;
                    }
                    let kind = origin(source, writer, valid());
                    if kind == Origin::Unrelated {
                        return CopyResult::Cancelled;
                    }
                    // A new physical Copy gesture takes precedence over our
                    // snapshot. Never restore over a new user-initiated copy.
                    if copying() {
                        return CopyResult::Cancelled;
                    }
                    if wps
                        && kind == Origin::Same
                        && IsClipboardFormatAvailable(CF_UNICODETEXT as u32) == 0
                        && Instant::now() < until
                    {
                        // Release the lock while the owner finishes publishing.
                        // Revalidate the owner on the next iteration.
                        drop(open);
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    let text = open.text();
                    // Keep the clipboard open from validation to restore. An
                    // unrelated copy must never be overwritten on a later poll.
                    if owner != GetClipboardOwner() || copying() {
                        return CopyResult::Cancelled;
                    }
                    if !open.restore(self.saved) {
                        return CopyResult::Failed("未能完整还原剪贴板，请检查后重试。");
                    }
                    return match text {
                        Some(s) => CopyResult::Review(s),
                        None => CopyResult::Failed(UNAVAILABLE),
                    };
                }
            }
            if Instant::now() >= until {
                return CopyResult::Failed(UNAVAILABLE);
            }
            thread::sleep(Duration::from_millis(7));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn other_writers_are_never_used_or_overwritten() {
        let s = Source {
            root: 1,
            process: 2,
            focus: 3,
            focus_process: 4,
            host: Host::Wps,
            writer_view: 0,
        };
        assert_eq!(origin(s, 2, true), Origin::Same);
        assert_eq!(origin(s, 4, true), Origin::Same);
        assert_eq!(origin(s, 5, true), Origin::Unrelated);
        assert_eq!(origin(s, 0, true), Origin::Review);
        assert_eq!(origin(s, 0, false), Origin::Unrelated);
    }
}

#[cfg(test)]
mod isolated;
