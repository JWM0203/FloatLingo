//! Local settings. The full record is DPAPI-protected for the current user.
use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Provider {
    #[default]
    Google,
    Cloud,
    DeepSeek,
    Youdao,
    Offline,
}
impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeepSeek => "DeepSeek",
            Self::Youdao => "有道",
            Self::Google => "Google",
            Self::Cloud => "Google Cloud",
            Self::Offline => "本机离线",
        }
    }
    pub const ALL: [Self; 5] = [
        Self::Google,
        Self::Youdao,
        Self::Cloud,
        Self::Offline,
        Self::DeepSeek,
    ];
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: Provider,
    pub google: String,
    pub deepseek: String,
    pub app_id: String,
    pub secret: String,
    pub speech: String,
    pub speech_url: String,
    pub gpu: bool,
    pub auto: bool,
    pub compat_copy: bool,
    pub exclude: String,
    pub ocr_env: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: Provider::Google,
            google: String::new(),
            deepseek: String::new(),
            app_id: String::new(),
            secret: String::new(),
            speech: String::new(),
            speech_url: String::new(),
            gpu: false,
            auto: true,
            compat_copy: true,
            exclude: "KeePass.exe, 1Password.exe, Bitwarden.exe".into(),
            ocr_env: "paddleocr".into(),
        }
    }
}
pub fn home() -> Result<PathBuf, String> {
    env::var_os("FLOATLINGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("APPDATA").map(|x| PathBuf::from(x).join("FloatLingo")))
        .ok_or("找不到用户配置目录。".into())
}
fn protect(data: &[u8], save: bool) -> Result<Vec<u8>, String> {
    let a = CRYPT_INTEGER_BLOB {
        pbData: data.as_ptr().cast_mut(),
        cbData: data.len() as u32,
    };
    let mut b = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    unsafe {
        let ok = if save {
            CryptProtectData(
                &a,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut b,
            )
        } else {
            CryptUnprotectData(
                &a,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut b,
            )
        };
        if ok == 0 || b.pbData.is_null() {
            return Err("无法处理加密设置，请确认当前 Windows 用户。".into());
        }
        let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec();
        LocalFree(b.pbData.cast());
        Ok(v)
    }
}
impl Settings {
    pub fn load() -> Result<Self, String> {
        let path = home()?.join("settings.dpapi");
        if !path.exists() {
            return Ok(Self::default());
        }
        let b = fs::read(path).map_err(|_| "无法读取本地配置。")?;
        serde_json::from_slice(&protect(&b, false)?).map_err(|_| "配置文件格式无效。".into())
    }
    pub fn save(&self) -> Result<(), String> {
        let dir = home()?;
        let err = "设置保存失败，请检查用户目录的写入权限。";
        fs::create_dir_all(&dir).map_err(|_| err)?;
        let tmp = dir.join(format!("{}.tmp", uuid::Uuid::new_v4()));
        let data = serde_json::to_vec(self).map_err(|_| err)?;
        fs::write(&tmp, protect(&data, true)?).map_err(|_| err)?;
        fs::rename(&tmp, dir.join("settings.dpapi")).map_err(|_| err.into())
    }
    pub fn ready(&self, provider: Provider) -> bool {
        match provider {
            Provider::Google | Provider::Offline => true,
            Provider::Cloud => !self.google.trim().is_empty(),
            Provider::DeepSeek => !self.deepseek.trim().is_empty(),
            Provider::Youdao => !self.app_id.trim().is_empty() && !self.secret.trim().is_empty(),
        }
    }
    pub fn clean(&mut self) {
        for s in [
            &mut self.google,
            &mut self.deepseek,
            &mut self.app_id,
            &mut self.secret,
            &mut self.speech,
            &mut self.speech_url,
            &mut self.ocr_env,
        ] {
            *s = s.trim().to_string();
        }
        if self.ocr_env.is_empty() {
            self.ocr_env = "paddleocr".into()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_protection_round_trip() {
        let d = b"a synthetic non-secret";
        let b = protect(d, true).unwrap();
        assert_ne!(b, d);
        assert_eq!(protect(&b, false).unwrap(), d);
        assert!(protect(&b[..9], false).is_err());
    }
}
