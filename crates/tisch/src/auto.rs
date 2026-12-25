//! Late-bound calls through IDispatch, since the Remote Desktop control's interfaces are not in
//! the Windows metadata.

use windows::Win32::System::Com::{
    DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, IDispatch,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{GUID, HSTRING, PCWSTR, Result};

const LOCALE_USER_DEFAULT: u32 = 0x0400;

fn id(object: &IDispatch, name: &str) -> Result<i32> {
    let name = HSTRING::from(name);
    let names = [PCWSTR(name.as_ptr())];
    let mut id = 0;
    unsafe { object.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, LOCALE_USER_DEFAULT, &mut id) }?;
    Ok(id)
}

fn invoke(object: &IDispatch, name: &str, flags: DISPATCH_FLAGS, params: &DISPPARAMS) -> Result<VARIANT> {
    let id = id(object, name)?;
    let mut result = VARIANT::default();
    unsafe { object.Invoke(id, &GUID::zeroed(), LOCALE_USER_DEFAULT, flags, params, Some(&mut result), None, None) }?;
    Ok(result)
}

pub fn get(object: &IDispatch, name: &str) -> Result<VARIANT> {
    invoke(object, name, DISPATCH_PROPERTYGET, &DISPPARAMS::default())
}

pub fn get_object(object: &IDispatch, name: &str) -> Result<IDispatch> {
    IDispatch::try_from(&get(object, name)?)
}

pub fn put(object: &IDispatch, name: &str, value: &VARIANT) -> Result<()> {
    let mut named = DISPID_PROPERTYPUT;
    let params = DISPPARAMS {
        rgvarg: (value as *const VARIANT).cast_mut(),
        rgdispidNamedArgs: &mut named,
        cArgs: 1,
        cNamedArgs: 1,
    };
    invoke(object, name, DISPATCH_PROPERTYPUT, &params).map(drop)
}

pub fn call(object: &IDispatch, name: &str, args: &[VARIANT]) -> Result<VARIANT> {
    // IDispatch takes its arguments last to first.
    let mut reversed: Vec<VARIANT> = args.iter().rev().cloned().collect();
    let params = DISPPARAMS { rgvarg: reversed.as_mut_ptr(), cArgs: reversed.len() as u32, ..Default::default() };
    invoke(object, name, DISPATCH_METHOD, &params)
}
