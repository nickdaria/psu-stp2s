use crate::args::Args;
use anyhow::{Context, Result, bail};
use commkit::{Duration, Instant};
use commkit_hal_desktop::{SerialPortType, UartDevice};
use commkit_link_uart::UartConfig;
use commkit_modbus::{Client, HoldingRegisters, Runner};
use commkit_tp_modbus_rtu::{Error, RtuChannel, RtuTransport, Timing};

pub type BusError = commkit_modbus::Error<Error>;

pub fn list() -> Result<()> {
    let ports = commkit_hal_desktop::enumerate().context("enumerating serial ports")?;
    if ports.is_empty() {
        println!("No serial ports found.")
    }
    for p in ports {
        print!("{}\t", p.port_name);
        match p.port_type {
            SerialPortType::UsbPort(info) => println!(
                "USB {:04X}:{:04X}  {} {}  {}",
                info.vid,
                info.pid,
                info.manufacturer.unwrap_or_default(),
                info.product.unwrap_or_default(),
                info.serial_number.unwrap_or_default()
            ),
            other => println!("{other:?}"),
        }
    }
    Ok(())
}

pub fn open(args: &Args) -> Result<impl HoldingRegisters<Error = BusError>> {
    let Some(port) = args.port.as_deref() else {
        bail!("select a port with --port (use 'stp2s list' to enumerate)");
    };
    let config = UartConfig::new_8n1(args.baud.get());
    let timing = Timing::from_uart(config).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let link = UartDevice::<256>::open(port, config)
        .with_context(|| format!("opening {port} at {} baud", args.baud))?;
    let rtu = RtuChannel::new(link, RtuTransport::buffered_client(timing));
    let timeout = Duration::from_ticks(u64::from(args.timeout_ms.get()) * 1000);
    let client = Client::with_route(rtu, args.unit, timeout);
    let epoch = std::time::Instant::now();
    Ok(Runner::new(
        client,
        move |channel: &mut RtuChannel<UartDevice<256>>| {
            std::thread::sleep(std::time::Duration::from_millis(1));
            let now = Instant::from_ticks(epoch.elapsed().as_micros() as u64);
            channel.poll(now);
            now
        },
    ))
}
