//! What the probes share: measuring the heap and loading the web server.

use std::error::Error;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread::sleep;
use std::time::{Duration, Instant};

use esp_idf_svc::sys;

pub const PAGE: [u8; 8 * 1024] = [b'x'; 8 * 1024];
/// Each request takes two sockets, because the board is both ends, and there are ten.
const PARALLEL_REQUESTS: usize = 3;
const LOAD: Duration = Duration::from_secs(20);

pub fn measure(stage: &str) {
    let caps = sys::MALLOC_CAP_INTERNAL | sys::MALLOC_CAP_8BIT;
    // SAFETY: these functions only read the state of the heap.
    let (free, min, largest) = unsafe {
        (
            sys::heap_caps_get_free_size(caps),
            sys::heap_caps_get_minimum_free_size(caps),
            sys::heap_caps_get_largest_free_block(caps),
        )
    };
    println!("MEASURE,{stage},{free},{min},{largest}");
}

/// Opens every connection before reading any answer, so that they overlap.
fn request_pages() -> Result<usize, Box<dyn Error>> {
    let mut streams = Vec::new();
    for _ in 0..PARALLEL_REQUESTS {
        let mut stream = TcpStream::connect("127.0.0.1:80")?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.write_all(b"GET / HTTP/1.1\r\nHost: probe\r\nConnection: close\r\n\r\n")?;
        streams.push(stream);
    }
    let mut complete = 0;
    for mut stream in streams {
        let (mut total, mut buf) = (0, [0; 512]);
        while total < PAGE.len() {
            match stream.read(&mut buf)? {
                0 => break,
                n => total += n,
            }
        }
        complete += usize::from(total >= PAGE.len());
    }
    Ok(complete)
}

/// Requests pages for a while. `each_round` runs between rounds.
pub fn load(stage: &str, mut each_round: impl FnMut()) {
    // SAFETY: it only resets the statistics of the heap.
    unsafe { sys::heap_caps_monitor_local_minimum_free_size_start() };
    let (start, mut requests, mut complete, mut errors) = (Instant::now(), 0, 0, 0);
    while start.elapsed() < LOAD {
        requests += PARALLEL_REQUESTS;
        match request_pages() {
            Ok(n) => complete += n,
            Err(error) => {
                errors += 1;
                log::warn!("round failed: {error}");
            }
        }
        each_round();
        sleep(Duration::from_millis(50));
    }
    measure(stage);
    println!("LOAD,{requests},{complete},{errors}");
    // SAFETY: as above.
    unsafe { sys::heap_caps_monitor_local_minimum_free_size_stop() };
}
