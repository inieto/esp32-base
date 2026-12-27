//! What the probes share: measuring the heap and loading the web server.

use std::error::Error;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread::sleep;
use std::time::{Duration, Instant};

use esp32_base_adapters_idf::heap::{Heap, LocalMinimum};

pub(crate) const PAGE: [u8; 8 * 1024] = [b'x'; 8 * 1024];
/// Each request takes two sockets, because the board is both ends, and there are ten.
const PARALLEL_REQUESTS: usize = 3;
const LOAD: Duration = Duration::from_secs(20);

pub(crate) fn measure(stage: &str) {
    let heap = Heap::now();
    println!(
        "MEASURE,{stage},{},{},{}",
        heap.free, heap.minimum, heap.largest_block
    );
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
    let mut complete: usize = 0;
    for mut stream in streams {
        let (mut total, mut buf) = (0_usize, [0; 512]);
        while total < PAGE.len() {
            match stream.read(&mut buf)? {
                0 => break,
                n => total = total.saturating_add(n),
            }
        }
        complete = complete.saturating_add(usize::from(total >= PAGE.len()));
    }
    Ok(complete)
}

/// Requests pages for a while. `each_round` runs between rounds.
pub(crate) fn load(stage: &str, mut each_round: impl FnMut()) -> Result<(), Box<dyn Error>> {
    let _minimum = LocalMinimum::start()?;
    let start = Instant::now();
    let (mut requests, mut complete, mut errors) = (0_usize, 0_usize, 0_u32);
    while start.elapsed() < LOAD {
        requests = requests.saturating_add(PARALLEL_REQUESTS);
        match request_pages() {
            Ok(n) => complete = complete.saturating_add(n),
            Err(error) => {
                errors = errors.saturating_add(1);
                log::warn!("round failed: {error}");
            }
        }
        each_round();
        sleep(Duration::from_millis(50));
    }
    measure(stage);
    println!("LOAD,{requests},{complete},{errors}");
    Ok(())
}
