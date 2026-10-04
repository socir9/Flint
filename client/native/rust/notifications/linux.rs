use super::{Activation, Notice, Reporter, State};
use futures_util::StreamExt;
use orbitchat::network::api::ApiClient;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;
use zbus::zvariant::OwnedValue;

type Live = BTreeMap<u32, (Notice, Instant)>;
async fn close(proxy: &zbus::Proxy<'_>, id: u32) {
    let _ = tokio::time::timeout(
        Duration::from_millis(500),
        proxy.call::<_, _, ()>("CloseNotification", &(id,)),
    )
    .await;
}
async fn clear(proxy: &zbus::Proxy<'_>, live: &mut Live) {
    for id in live.keys().copied().collect::<Vec<_>>() {
        close(proxy, id).await;
    }
    live.clear();
}
fn allowed(notice: Notice, state: State, api: &ApiClient) -> bool {
    state.enabled && state.epoch == notice.epoch && api.epoch() == notice.epoch
}

pub(super) async fn run(
    api: Arc<ApiClient>,
    mut notices: mpsc::Receiver<Notice>,
    mut status: watch::Receiver<State>,
    stop: CancellationToken,
    activate: Activation,
    report: Reporter,
) {
    while !stop.is_cancelled() {
        let connection = match tokio::time::timeout(
            Duration::from_secs(2),
            zbus::Connection::session(),
        )
        .await
        {
            Ok(Ok(value)) => value,
            _ => {
                while let Ok(notice) = notices.try_recv() {
                    if allowed(notice, *status.borrow(), &api) {
                        report(notice.epoch);
                    }
                }
                tokio::select! {_=stop.cancelled()=>return,_=tokio::time::sleep(Duration::from_millis(500))=>{}}
                continue;
            }
        };
        let Ok(proxy) = zbus::Proxy::new(
            &connection,
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
        )
        .await
        else {
            return;
        };
        let (Ok(mut actions), Ok(mut closed)) = (
            proxy.receive_signal("ActionInvoked").await,
            proxy.receive_signal("NotificationClosed").await,
        ) else {
            return;
        };
        let mut live = Live::new();
        let mut session = api.cancel_token().await;
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        loop {
            tokio::select! {
                biased;
                _=stop.cancelled()=>{clear(&proxy,&mut live).await;return;}
                _=session.cancelled()=>{clear(&proxy,&mut live).await;session=api.cancel_token().await;}
                changed=status.changed()=>{
                    if changed.is_err() {clear(&proxy,&mut live).await;return;}
                    let current=*status.borrow();
                    if !current.enabled || live.values().any(|(notice,_)|notice.epoch!=current.epoch) {clear(&proxy,&mut live).await;}
                }
                action=actions.next()=>{
                    let Some(action)=action else {break};
                    if let Ok((id,action))=action.body().deserialize::<(u32,String)>()
                        && action=="default" && let Some((notice,_))=live.remove(&id) {
                        close(&proxy,id).await;
                        if allowed(notice,*status.borrow(),&api) {activate(notice);}
                    }
                }
                event=closed.next()=>{
                    let Some(event)=event else {break};
                    if let Ok((id,_))=event.body().deserialize::<(u32,u32)>() {live.remove(&id);}
                }
                _=tick.tick()=>{
                    let expired=live.iter().filter(|(_,(_,start))|start.elapsed()>=Duration::from_secs(10)).map(|(id,_)|*id).collect::<Vec<_>>();
                    for id in expired {live.remove(&id);close(&proxy,id).await;}
                }
                notice=notices.recv()=>{
                    let Some(notice)=notice else {clear(&proxy,&mut live).await;return};
                    if !allowed(notice,*status.borrow(),&api) {continue;}
                    if live.len()>=8 && let Some(id)=live.keys().next().copied() {live.remove(&id);close(&proxy,id).await;}
                    let hints=HashMap::from([("suppress-sound",OwnedValue::from(true))]);
                    let body=("OrbitChat",0_u32,"","OrbitChat","You have a new message.",vec!["default","Open OrbitChat"],hints,8000_i32);
                    match tokio::time::timeout(Duration::from_secs(2),proxy.call::<_,_,u32>("Notify",&body)).await {
                        Ok(Ok(id))=>{if allowed(notice,*status.borrow(),&api) {live.insert(id,(notice,Instant::now()));}else{close(&proxy,id).await;}}
                        _=>report(notice.epoch),
                    }
                }
            }
        }
        clear(&proxy, &mut live).await;
    }
}

#[derive(Default)]
struct Evidence {
    shown: std::sync::atomic::AtomicUsize,
    closed: std::sync::atomic::AtomicUsize,
}
struct Fixture(Arc<Evidence>);
#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Fixture {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app: &str,
        replaces: u32,
        icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expires: i32,
    ) -> u32 {
        assert_eq!(
            (app, summary, body),
            ("OrbitChat", "OrbitChat", "You have a new message.")
        );
        assert_eq!(replaces, 0);
        assert!(icon.is_empty());
        assert_eq!(expires, 8000);
        assert_eq!(actions, ["default", "Open OrbitChat"]);
        assert!(bool::try_from(hints.get("suppress-sound").unwrap()).unwrap());
        (self
            .0
            .shown
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1) as u32
    }
    fn close_notification(&self, _id: u32) {
        self.0
            .closed
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    #[zbus(signal)]
    async fn action_invoked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        action: &str,
    ) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn notification_closed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;
}
pub(super) fn verify_system() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("ORBITCHAT_ISOLATED_DESKTOP").as_deref() != Ok("1")
        || !std::path::Path::new("/.dockerenv").is_file()
        || !std::env::var("DBUS_SESSION_BUS_ADDRESS")
            .unwrap_or_default()
            .starts_with("unix:")
    {
        return Err(
            "Native notification verification requires the owned Docker private session bus".into(),
        );
    }
    tokio::runtime::Runtime::new()?.block_on(async {
        use std::sync::atomic::{AtomicUsize,Ordering};
        use orbitchat::network::{endpoints::Endpoints,vault::MemoryVault};
        let evidence=Arc::new(Evidence::default());
        let server=zbus::connection::Builder::session()?.name("org.freedesktop.Notifications")?
            .serve_at("/org/freedesktop/Notifications",Fixture(evidence.clone()))?.build().await?;
        let api=Arc::new(ApiClient::new(Endpoints::new("http://127.0.0.1:9/api/v1/",true)?,Arc::new(MemoryVault::default()))?);
        let (sender,receiver)=mpsc::channel(16);let (status,changes)=watch::channel(State {enabled:true,epoch:0});
        let stop=CancellationToken::new();let activations=Arc::new(AtomicUsize::new(0));let observed=activations.clone();let failures=Arc::new(AtomicUsize::new(0));let failed=failures.clone();
        let task=tokio::spawn(run(api.clone(),receiver,changes,stop.clone(),Arc::new(move |_| {observed.fetch_add(1,Ordering::SeqCst);}),Arc::new(move |_| {failed.fetch_add(1,Ordering::SeqCst);})));
        sender.send(Notice {epoch:0,message:uuid::Uuid::from_u128(1)}).await?;
        wait_count(&evidence.shown,1).await?;
        let interface=server.object_server().interface::<_,Fixture>("/org/freedesktop/Notifications").await?;
        Fixture::action_invoked(interface.signal_emitter(),1,"default").await?;
        wait_count(&activations,1).await?;
        Fixture::action_invoked(interface.signal_emitter(),1,"default").await?;
        sender.send(Notice {epoch:0,message:uuid::Uuid::from_u128(2)}).await?;
        wait_count(&evidence.shown,2).await?;
        api.invalidate().await;
        wait_count(&evidence.closed,2).await?;
        Fixture::action_invoked(interface.signal_emitter(),2,"default").await?;
        status.send_replace(State {enabled:false,epoch:api.epoch()});
        sender.send(Notice {epoch:api.epoch(),message:uuid::Uuid::from_u128(3)}).await?;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(evidence.shown.load(Ordering::SeqCst),2);assert_eq!(activations.load(Ordering::SeqCst),1);assert_eq!(failures.load(Ordering::SeqCst),0);
        stop.cancel();task.await?;
        drop(interface);server.close().await?;
        let (sender,receiver)=mpsc::channel(2);
        let (_status,changes)=watch::channel(State{enabled:true,epoch:api.epoch()});
        let stop=CancellationToken::new();let unavailable=Arc::new(AtomicUsize::new(0));let observed=unavailable.clone();
        let task=tokio::spawn(run(api.clone(),receiver,changes,stop.clone(),Arc::new(|_|{}),Arc::new(move |_|{observed.fetch_add(1,Ordering::SeqCst);})));
        sender.send(Notice{epoch:api.epoch(),message:uuid::Uuid::from_u128(4)}).await?;
        wait_count(&unavailable,1).await?;
        stop.cancel();tokio::time::timeout(Duration::from_secs(3),task).await??;
        println!("PASS: real private D-Bus Notify payload/privacy/silent hint, exactly-once activation, CloseNotification, epoch invalidation, disabled gate and worker shutdown; no host notifications");
        Ok::<_,Box<dyn std::error::Error>>(())
    })
}
async fn wait_count(
    value: &std::sync::atomic::AtomicUsize,
    count: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    for _ in 0..300 {
        if value.load(std::sync::atomic::Ordering::SeqCst) >= count {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Err(format!("Native notification protocol timed out waiting for counter {count}").into())
}
