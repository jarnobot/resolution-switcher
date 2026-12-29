//! Right-click menu of the taskbar button.

use std::path::Path;

#[cfg(not(windows))]
pub fn setup(_settings_exe: Option<&Path>) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn setup(settings_exe: Option<&Path>) -> Result<(), Box<dyn std::error::Error>> {
    let toggle_exe = std::env::current_exe()?;
    // Declared first so it is dropped last, after every COM object.
    let _com = win::ComGuard::new()?;

    let native = win::task(&toggle_exe, crate::cli::NATIVE_FLAG, "Switch to native")?;
    let custom = win::task(&toggle_exe, crate::cli::CUSTOM_FLAG, "Switch to custom")?;
    let settings = settings_exe
        .map(|exe| win::task(exe, "", "Open settings"))
        .transpose()?;

    let tasks: Vec<_> = [Some(native), Some(custom), settings].into_iter().flatten().collect();
    win::commit(&tasks)?;
    Ok(())
}

#[cfg(windows)]
mod win {
    use std::path::Path;
    use windows::{
        core::{Interface, Result, HSTRING, PROPVARIANT},
        Win32::{
            Storage::EnhancedStorage::PKEY_Title,
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_APARTMENTTHREADED,
            },
            UI::Shell::{
                Common::{IObjectArray, IObjectCollection},
                DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
                PropertiesSystem::IPropertyStore,
                ShellLink,
            },
        },
    };

    pub struct ComGuard;

    impl ComGuard {
        pub fn new() -> Result<Self> {
            // SAFETY: balanced by CoUninitialize in Drop.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
            Ok(Self)
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            // SAFETY: a ComGuard only exists after CoInitializeEx succeeded.
            unsafe { CoUninitialize() }
        }
    }

    pub fn task(exe: &Path, args: &str, title: &str) -> Result<IShellLinkW> {
        let exe = HSTRING::from(exe);
        // SAFETY: COM is initialised by the caller's ComGuard; strings outlive the calls.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&exe)?;
            link.SetArguments(&HSTRING::from(args))?;
            link.SetIconLocation(&exe, 0)?;

            let props: IPropertyStore = link.cast()?;
            props.SetValue(&PKEY_Title, &PROPVARIANT::from(title))?;
            props.Commit()?;
            Ok(link)
        }
    }

    pub fn commit(tasks: &[IShellLinkW]) -> Result<()> {
        // SAFETY: COM is initialised by the caller's ComGuard.
        unsafe {
            // No explicit AUMID: Windows then uses the path-based ID, which is
            // what it assigned to the pinned taskbar shortcut.
            let list: ICustomDestinationList =
                CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
            let mut min_slots = 0u32;
            let _removed: IObjectArray = list.BeginList(&mut min_slots)?;

            let items: IObjectCollection =
                CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
            for task in tasks {
                items.AddObject(task)?;
            }
            list.AddUserTasks(&items.cast::<IObjectArray>()?)?;
            list.CommitList()
        }
    }
}
