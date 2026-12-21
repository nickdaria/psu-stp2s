use super::{args::Args, commands};
use clap::{CommandFactory, Parser};
use commkit::{Duration, Instant};
use commkit_hal_desktop::{SerialIo, UartLink};
use commkit_link_uart::UartConfig;
use commkit_modbus::{Client, Error, ResponseError, Runner};
use commkit_tp_modbus_rtu::{RtuChannel, RtuTransport, Timing, decode, encode};
use psu_stp2s::Stp2s;
use std::cell::Cell;
use std::collections::VecDeque;
use std::io::{self, Read, Write};

#[test]
fn cli_validation() {
    Args::command().debug_assert();
    for invalid in [
        "set voltage -1",
        "set current 0.0005",
        "set voltage NaN",
        "set voltage 1e5",
        "address 0 --confirm",
        "address 4",
        "set-opp-raw 1",
        "write-register 1 1",
        "read-register 0x10 5",
        "--unit 251 read",
        "watch --interval-ms 0",
    ] {
        assert!(
            Args::try_parse_from(["stp2s"].into_iter().chain(invalid.split_whitespace())).is_err(),
            "{invalid}"
        );
    }
}
#[derive(Default)]
struct Port {
    frames: Vec<Vec<u8>>,
    tx: Vec<u8>,
    rx: VecDeque<u8>,
    pause: Cell<bool>,
}
impl SerialIo for Port {
    fn bytes_to_read(&self) -> io::Result<u32> {
        Ok(if self.pause.replace(false) {
            0
        } else {
            self.rx.len() as u32
        })
    }
    fn bytes_to_write(&self) -> io::Result<u32> {
        Ok(0)
    }
    fn clear(&self) -> io::Result<()> {
        Ok(())
    }
}
impl Write for Port {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let n = data.len().min(3);
        self.tx.extend_from_slice(&data[..n]);
        if self.tx.len() == 8 {
            let frame = core::mem::take(&mut self.tx);
            let (id, pdu) = decode(&frame).unwrap();
            assert_eq!(id, 1);
            let mut buf = [0; 32];
            let reply = match pdu {
                [3, 0, 5, 0, 1] => &[3, 2, 2, 0x33][..],
                [3, 0, 20, 0, 2] => &[3, 4, 12, 128, 39, 216],
                [3, 0, 16, 0, 4] => &[3, 8, 1, 74, 0, 100, 0, 0, 1, 74],
                [6, ..] => pdu,
                _ => &[0x83, 2],
            };
            let size = encode(id, reply, &mut buf).unwrap();
            self.rx.extend(&buf[..size]);
            self.frames.push(frame);
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Read for Port {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        self.pause.set(true);
        data[0] = self.rx.pop_front().unwrap();
        Ok(1)
    }
}
#[test]
fn cli_through_desktop_uart_with_partial_io() {
    let link = UartLink::<_, 256>::new(Port::default()).unwrap();
    let t = Timing::from_uart(UartConfig::new_8n1(9600)).unwrap();
    let channel = RtuChannel::new(link, RtuTransport::buffered_client(t));
    let c = Client::new(channel, 1, Duration::from_ticks(200000)).unwrap();
    let mut ticks = 0;
    let mut device = Stp2s::new(Runner::new(
        c,
        move |rtu: &mut RtuChannel<UartLink<Port, 256>>| {
            ticks += 5000;
            assert!(ticks < 2000000);
            let now = Instant::from_ticks(ticks);
            rtu.poll(now);
            now
        },
    ));
    let mut run = |line: &str| {
        let args = Args::try_parse_from(
            ["stp2s", "-p", "MOCK"]
                .into_iter()
                .chain(line.split_whitespace()),
        )
        .unwrap();
        commands::execute(&mut device, &args.command)
    };
    run("read measurements").unwrap();
    run("set voltage 3.30").unwrap();
    run("output off").unwrap();
    assert_eq!(
        run("read-register 0x37"),
        Err(psu_stp2s::Error::Bus(Error::Protocol(
            ResponseError::Exception(2)
        )))
    );
    let mut link = device.into_inner().into_client().into_channel().into_link();
    let frames = &link.inner().frames;
    assert_eq!(frames.len(), 6);
    assert_eq!(frames[2], [1, 3, 0, 16, 0, 4, 0x45, 0xcc]);
    assert_eq!(&frames[3][..6], &[1, 6, 0, 48, 1, 74]);
    assert_eq!(frames[4], [1, 6, 0, 1, 0, 0, 0xd8, 0x0a]);
}
