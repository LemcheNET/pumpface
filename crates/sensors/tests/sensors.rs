//! The readings, from made-up files and a made-up OpenLinkHub.

use pumpface_sensors::{HubReader, Kernel, parse_hub};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const HUB: &str = r#"{"code":200,"status":1,"devices":{
  "A":{"GetDevice":{"devices":{"0":{"name":"PSU","rpm":0,"temperature":0,"ContainsPump":false}}}},
  "B":{"GetDevice":{"devices":{
    "13":{"name":"Fan","rpm":417,"temperature":0,"AIO":false},
    "1":{"name":"Cooler","rpm":2142,"temperature":37.6,"AIO":true},
    "2":{"name":"Screen","rpm":756,"temperature":50.7,"AIO":false}}}},
  "C":{"GetDevice":null},
  "D":{"GetDevice":{"devices":null}}}}"#;

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn kernel_readings() {
    let root = tempfile::tempdir().unwrap();
    let write = |file: &str, text: &str| write(root.path(), file, text);
    write("proc/stat", "cpu  100 0 100 700 100 0 0 0 50 0\ncpu0 1 2 3\n");
    write("proc/meminfo", "MemTotal:  1000 kB\nMemFree:  100 kB\nMemAvailable:  250 kB\n");
    write("sys/class/hwmon/hwmon0/name", "nvme\n");
    write("sys/class/hwmon/hwmon0/temp1_input", "99000\n");
    write("sys/class/hwmon/hwmon1/name", "k10temp\n");
    write("sys/class/hwmon/hwmon1/temp1_input", "41125\n");
    write("sys/class/hwmon/hwmon2/name", "corsairpsu\n");
    write("sys/class/hwmon/hwmon2/power1_input", "214000000\n");
    for (chip, total, temperature) in [(3, 1000, "30000"), (4, 8000, "51000"), (5, 500, "35000")] {
        let chip = format!("sys/class/hwmon/hwmon{chip}");
        write(&format!("{chip}/name"), "amdgpu\n");
        write(&format!("{chip}/temp1_input"), temperature);
        write(&format!("{chip}/device/mem_info_vram_total"), &total.to_string());
        write(&format!("{chip}/device/mem_info_vram_used"), "400");
    }

    let mut kernel = Kernel::new(root.path());
    let first = kernel.read();
    assert!(!first.contains_key("cpu.load"));
    assert_eq!(first["cpu.temperature"], 41.125);
    assert_eq!(first["memory.used"], 75.0);
    assert_eq!(first["psu.power"], 214.0);
    assert!(!first.contains_key("psu.temperature"));
    // The card with the most memory.
    assert_eq!(first["gpu.temperature"], 51.0);
    assert_eq!(first["gpu.memory.used"], 5.0);

    // 200 more in total, of which 50 busy.
    write("proc/stat", "cpu  130 0 120 800 150 0 0 0 90 0\n");
    assert_eq!(kernel.read()["cpu.load"], 25.0);
    // No time has passed: no reading, and no division by zero.
    assert!(!kernel.read().contains_key("cpu.load"));
}

#[test]
fn nonsense_from_the_kernel_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "proc/stat", "cpu  1 2\n");
    write(root.path(), "proc/meminfo", "MemTotal: 0 kB\nMemAvailable: x kB\n");
    write(root.path(), "sys/class/hwmon/hwmon0/name", "k10temp");
    write(root.path(), "sys/class/hwmon/hwmon0/temp1_input", "nan");
    assert!(Kernel::new(root.path()).read().is_empty());
    assert!(Kernel::new(root.path().join("missing")).read().is_empty());
}

#[test]
fn pump_and_coolant_come_from_the_cooler() {
    let values = parse_hub(HUB.as_bytes()).unwrap();
    assert_eq!(values["pump.speed"], 2142.0);
    assert_eq!(values["coolant.temperature"], 37.6);
    assert_eq!(values.len(), 2);

    let stopped = parse_hub(&HUB.replace("2142", "0").replace("37.6", "0").into_bytes()).unwrap();
    assert_eq!(stopped["pump.speed"], 0.0);
    assert!(!stopped.contains_key("coolant.temperature"));

    assert!(parse_hub(br#"{"devices":{}}"#).unwrap().is_empty());
    for nonsense in ["", "[]", "{}", r#"{"devices":7}"#, "<html>"] {
        assert!(parse_hub(nonsense.as_bytes()).is_none(), "{nonsense}");
    }
}

#[test]
fn asks_the_hub_over_http() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let reader = HubReader::start(server.local_addr().unwrap());
    assert!(reader.latest().is_empty());
    let answer = thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut request = [0; 512];
        let length = stream.read(&mut request).unwrap();
        write!(stream, "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{HUB}").unwrap();
        String::from_utf8_lossy(&request[..length]).into_owned()
    });
    assert!(answer.join().unwrap().starts_with("GET /api/devices/ HTTP/1.0\r\n"));
    let start = Instant::now();
    while reader.latest().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(5), "no readings");
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(reader.latest()["pump.speed"], 2142.0);
}
