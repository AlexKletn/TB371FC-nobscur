use std::{io, time::Duration};

use futures_util::StreamExt;

use crate::orientation::{self, Orientation};

const SERVICE: &str = "net.hadess.SensorProxy";
const OBJECT: &str = "/net/hadess/SensorProxy";
const PROPERTY: &str = "AccelerometerOrientation";
const RETRY_DELAY: Duration = Duration::from_secs(3);

pub(crate) fn watch(mut on_change: impl FnMut(Orientation)) -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut current = Orientation::default();
        let mut last_error = None;
        loop {
            let result = subscribe(|value| {
                if let Some(next) = orientation::update(&mut current, orientation::parse(value)) {
                    on_change(next);
                }
            })
            .await;
            let error = result.err().map(|error| error.to_string());
            if error != last_error {
                if let Some(error) = &error {
                    eprintln!("sonare-audiod: orientation sensor unavailable: {error}");
                }
                last_error = error;
            }
            tokio::time::sleep(RETRY_DELAY).await;
        }
    })
}

async fn subscribe(mut on_value: impl FnMut(&str)) -> zbus::Result<()> {
    // SensorProxy releases claims when their D-Bus connection closes.
    let connection = zbus::Connection::system().await?;
    let proxy = zbus::Proxy::new(&connection, SERVICE, OBJECT, SERVICE).await?;
    let mut owners = proxy.receive_owner_changed().await?;
    let mut orientations = proxy.receive_property_changed::<String>(PROPERTY).await;

    match proxy.call::<_, _, ()>("ClaimAccelerometer", &()).await {
        Ok(()) => {}
        Err(zbus::Error::MethodError(name, _, _))
            if name.as_str() == "org.freedesktop.DBus.Error.AccessDenied" =>
        {
            // SensorProxy still publishes orientation while another client holds a claim.
            eprintln!("sonare-audiod: accelerometer claim denied; watching shared orientation");
        }
        Err(error) => return Err(error),
    }
    let initial = proxy.get_property::<String>(PROPERTY).await?;
    on_value(&initial);

    loop {
        tokio::select! {
            biased;
            _ = owners.next() => return Ok(()),
            value = orientations.next() => {
                let Some(value) = value else {
                    return Ok(());
                };
                on_value(&value.get().await?);
            }
        }
    }
}
