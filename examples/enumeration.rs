use cpal2::traits::{Duplex, Host};

fn main() -> cpal2::CpalResult<()> {
    let host = cpal2::host::alsa::Host::new().unwrap();

    for peer in host.peers()? {
        println!("{peer:?}");
    }

    Ok(())
}