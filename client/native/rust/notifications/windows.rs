//! WinRT toasts on one owned MTA thread. No process, script or browser is used.
//! The owned Start-menu AppUserModelID shortcut is created only on opt-in delivery.
use super::{Activation, Notice, Reporter, State};
use ::windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{ToastNotification, ToastNotificationManager, ToastNotifier},
    Win32::{
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ,
                StructuredStorage::PROPVARIANT,
            },
            Variant::VT_LPWSTR,
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
        UI::Shell::{
            FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, PropertiesSystem::IPropertyStore,
            SHGetKnownFolderPath, SHStrDupW, SetCurrentProcessExplicitAppUserModelID, ShellLink,
        },
    },
    core::{HSTRING, Interface, w},
};
use orbitchat::network::api::ApiClient;
use std::{
    collections::VecDeque,
    os::windows::fs::MetadataExt,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

const APP_ID: &str = "OrbitChat.Native";
// No untrusted text is interpolated into XML or OS notification history.
const XML: &str = r#"<toast><visual><binding template="ToastGeneric"><text>OrbitChat</text><text>You have a new message.</text></binding></visual><audio silent="true"/></toast>"#;
struct Apartment;
impl Apartment {
    fn new() -> ::windows::core::Result<Self> {
        // SAFETY: this fresh owned thread has no COM apartment. Drop balances it.
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

fn ensure_shortcut() -> Result<(), Box<dyn std::error::Error>> {
    // SAFETY: called on the initialized owned COM thread; API-returned strings
    // are copied before CoTaskMemFree. Only our fixed AppUserModelID is written.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)?;
        let text = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        let path = PathBuf::from(text?).join("OrbitChat Native.lnk");
        let executable = std::env::current_exe()?;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        let properties: IPropertyStore = link.cast()?;
        match std::fs::symlink_metadata(&path) {
            Ok(details) => {
                if !details.is_file() || details.file_attributes() & 0x400 != 0 {
                    return Err("Notification shortcut is not a regular owned file".into());
                }
                file.Load(&HSTRING::from(path.as_os_str()), STGM_READ)?;
                if properties.GetValue(&PKEY_AppUserModel_ID)?.to_string() != APP_ID {
                    return Err("A different application owns the notification shortcut".into());
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        link.SetPath(&HSTRING::from(executable.as_os_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(
            executable
                .parent()
                .ok_or("Missing executable directory")?
                .as_os_str(),
        ))?;
        link.SetDescription(w!("OrbitChat native desktop client"))?;
        link.SetArguments(w!(""))?;
        let mut value = PROPVARIANT::default();
        let fields = &mut *value.Anonymous.Anonymous;
        fields.vt = VT_LPWSTR;
        fields.Anonymous.pwszVal = SHStrDupW(w!("OrbitChat.Native"))?;
        properties.SetValue(&PKEY_AppUserModel_ID, &value)?;
        properties.Commit()?;
        let temporary = tempfile::Builder::new()
            .prefix("orbitchat-notification-")
            .suffix(".lnk")
            .tempfile_in(path.parent().ok_or("Missing shortcut directory")?)?
            .into_temp_path();
        file.Save(&HSTRING::from(temporary.as_os_str()), true)?;
        temporary.persist(&path)?;
        SetCurrentProcessExplicitAppUserModelID(w!("OrbitChat.Native"))?;
    }
    Ok(())
}
struct Entry {
    toast: ToastNotification,
    token: i64,
    tag: HSTRING,
    notice: Notice,
    created: Instant,
    fired: Arc<AtomicBool>,
}
struct Backend {
    notifier: ToastNotifier,
    entries: VecDeque<Entry>,
    next: u64,
    group: HSTRING,
}
impl Backend {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        ensure_shortcut()?;
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&APP_ID.into())?;
        Ok(Self {
            notifier,
            entries: VecDeque::new(),
            next: 0,
            group: uuid::Uuid::new_v4().simple().to_string().into(),
        })
    }
    fn remove(&self, entry: Entry) {
        let _ = entry.toast.RemoveActivated(entry.token);
        let _ = self.notifier.Hide(&entry.toast);
        if let Ok(history) = ToastNotificationManager::History() {
            let _ = history.RemoveGroupedTagWithId(&entry.tag, &self.group, &APP_ID.into());
        }
    }
    fn clear(&mut self) {
        while let Some(entry) = self.entries.pop_front() {
            self.remove(entry);
        }
    }
    fn expire(&mut self) {
        let mut retained = VecDeque::new();
        while let Some(entry) = self.entries.pop_front() {
            if entry.created.elapsed() >= Duration::from_secs(10)
                || entry.fired.load(Ordering::SeqCst)
            {
                self.remove(entry);
            } else {
                retained.push_back(entry);
            }
        }
        self.entries = retained;
    }
    fn show(
        &mut self,
        notice: Notice,
        activate: Activation,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.entries.len() >= 8
            && let Some(old) = self.entries.pop_front()
        {
            self.remove(old);
        }
        let document = XmlDocument::new()?;
        document.LoadXml(&XML.into())?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        self.next = self.next.wrapping_add(1);
        let tag: HSTRING = format!("{:016x}", self.next).into();
        toast.SetTag(&tag)?;
        toast.SetGroup(&self.group)?;
        let fired = Arc::new(AtomicBool::new(false));
        let once = fired.clone();
        let handler = TypedEventHandler::new(move |_, _| {
            if !once.swap(true, Ordering::SeqCst) {
                activate(notice);
            }
            Ok(())
        });
        let token = toast.Activated(&handler)?;
        if let Err(error) = self.notifier.Show(&toast) {
            let _ = toast.RemoveActivated(token);
            return Err(error.into());
        }
        self.entries.push_back(Entry {
            toast,
            token,
            tag,
            notice,
            created: Instant::now(),
            fired,
        });
        Ok(())
    }
}
impl Drop for Backend {
    fn drop(&mut self) {
        self.clear();
    }
}

pub(super) fn run(
    api: Arc<ApiClient>,
    mut notices: mpsc::Receiver<Notice>,
    mut status: watch::Receiver<State>,
    stop: CancellationToken,
    activate: Activation,
    report: Reporter,
) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    let apartment = Apartment::new();
    runtime.block_on(async {
        let mut backend=None::<Backend>;let mut session=api.cancel_token().await;
        let mut tick=tokio::time::interval(Duration::from_millis(250));
        loop {
            tokio::select! {
                biased;
                _=stop.cancelled()=>break,
                _=session.cancelled()=>{if let Some(backend)=&mut backend {backend.clear();}session=api.cancel_token().await;}
                changed=status.changed()=>{
                    if changed.is_err() {break;}
                    let current=*status.borrow();
                    if let Some(backend)=&mut backend && (!current.enabled || backend.entries.iter().any(|entry|entry.notice.epoch!=current.epoch)) {backend.clear();}
                }
                _=tick.tick()=>{if let Some(backend)=&mut backend {backend.expire();}}
                notice=notices.recv()=>{
                    let Some(notice)=notice else {break};let current=*status.borrow();
                    if !current.enabled || current.epoch!=notice.epoch || api.epoch()!=notice.epoch {continue;}
                    if apartment.is_err() {report(notice.epoch);continue;}
                    if backend.is_none() {match Backend::new() {Ok(value)=>backend=Some(value),Err(_)=>{report(notice.epoch);continue;}}}
                    if backend.as_mut().unwrap().show(notice,activate.clone()).is_err() {report(notice.epoch);}
                    if api.epoch()!=notice.epoch {backend.as_mut().unwrap().clear();}
                }
            }
        }
        drop(backend);
    });
    drop(apartment);
}
