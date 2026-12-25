//! The Windows credential prompt. The password lives only in memory that is wiped as soon as
//! the control has it.

use crate::Error;
use std::ptr;
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND, WIN32_ERROR};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::Security::Credentials::{
    CRED_PACK_FLAGS, CREDUI_INFOW, CREDUIWIN_GENERIC, CredPackAuthenticationBufferW, CredUIPromptForWindowsCredentialsW,
    CredUnPackAuthenticationBufferW,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::WindowsProgramming::GetUserNameW;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

pub struct Credentials {
    pub user: String,
    pub domain: String,
    pub password: Secret,
}

/// A NUL-terminated wide string that is overwritten before its memory is given back.
pub struct Secret(Vec<u16>);

impl Secret {
    fn with_capacity(chars: usize) -> Secret {
        Secret(vec![0; chars + 1])
    }

    pub fn as_wide(&self) -> &[u16] {
        let end = self.0.iter().position(|&c| c == 0).unwrap_or(self.0.len());
        &self.0[..end]
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        scrub(self.0.as_mut_ptr(), self.0.len());
    }
}

/// Zeroes memory in a way the optimizer may not drop just because nothing reads it afterwards.
pub fn scrub<T: Default>(data: *mut T, len: usize) {
    for i in 0..len {
        unsafe { ptr::write_volatile(data.add(i), T::default()) };
    }
}

pub fn user_name() -> Result<String, Error> {
    let mut buf = [0u16; 257];
    let mut len = buf.len() as u32;
    unsafe { GetUserNameW(Some(PWSTR(buf.as_mut_ptr())), &mut len) }?;
    Ok(String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize]))
}

/// Asks for the password of `user`, or returns `None` when the person dismisses the prompt.
pub fn prompt(owner: HWND, user: &str, caption: &str, message: &str) -> Result<Option<Credentials>, Error> {
    let user = HSTRING::from(user);
    let mut size = 0;
    // The first call only reports the size and always fails.
    let _ = unsafe { CredPackAuthenticationBufferW(CRED_PACK_FLAGS(0), &user, w!(""), None, &mut size) };
    let mut packed = vec![0u8; size as usize];
    unsafe { CredPackAuthenticationBufferW(CRED_PACK_FLAGS(0), &user, w!(""), Some(packed.as_mut_ptr()), &mut size) }?;

    let caption = HSTRING::from(caption);
    let message = HSTRING::from(message);
    let info = CREDUI_INFOW {
        cbSize: size_of::<CREDUI_INFOW>() as u32,
        hwndParent: owner,
        pszMessageText: PCWSTR(message.as_ptr()),
        pszCaptionText: PCWSTR(caption.as_ptr()),
        hbmBanner: HBITMAP::default(),
    };
    let mut package = 0;
    let mut out = ptr::null_mut();
    let mut out_size = 0;
    let status = unsafe {
        CredUIPromptForWindowsCredentialsW(
            Some(&info),
            0,
            &mut package,
            Some(packed.as_ptr().cast()),
            size,
            &mut out,
            &mut out_size,
            None,
            CREDUIWIN_GENERIC,
        )
    };
    if status == ERROR_CANCELLED.0 {
        return Ok(None);
    }
    WIN32_ERROR(status).ok()?;

    let credentials = unpack(out, out_size);
    scrub(out.cast::<u8>(), out_size as usize);
    unsafe { CoTaskMemFree(Some(out)) };
    credentials.map(Some)
}

fn unpack(buf: *const core::ffi::c_void, size: u32) -> Result<Credentials, Error> {
    let mut user = [0u16; 514];
    let mut domain = [0u16; 338];
    let mut password = Secret::with_capacity(256);
    let (mut user_len, mut domain_len, mut password_len) = (user.len() as u32, domain.len() as u32, password.0.len() as u32);
    unsafe {
        CredUnPackAuthenticationBufferW(
            CRED_PACK_FLAGS(0),
            buf,
            size,
            Some(PWSTR(user.as_mut_ptr())),
            &mut user_len,
            Some(PWSTR(domain.as_mut_ptr())),
            Some(&mut domain_len),
            Some(PWSTR(password.0.as_mut_ptr())),
            &mut password_len,
        )
    }?;
    let text = |wide: &[u16]| String::from_utf16_lossy(&wide[..wide.iter().position(|&c| c == 0).unwrap_or(wide.len())]);
    Ok(Credentials { user: text(&user), domain: text(&domain), password })
}
