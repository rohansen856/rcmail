use std::thread;
use std::time::Duration;

fn main() {
    let domain = rcmail_core::mail_domain();
    let tick_seconds = rcmail_core::worker_tick_seconds();

    println!("rcmail worker scaffold started for domain {domain}");

    loop {
        println!("worker heartbeat: domain={domain} tick_seconds={tick_seconds}");
        thread::sleep(Duration::from_secs(tick_seconds));
    }
}

