#[cfg(all(
    target_os = "linux",
    feature = "alsa",
))]
pub mod alsa;

#[cfg(all(windows, feature = "asio"))]
pub mod asio;

#[cfg(all(
    any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "dragonfly",
        target_os = "windows",
        target_os = "macos",
    ),
    feature = "jack"
))]
#[cfg(feature = "jack")]
pub mod jack;

#[cfg(all(windows, feature = "wasapi"))]
pub mod ks;

#[cfg(all(
    any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "dragonfly",
    ),
    feature = "pipewire"
))]
pub mod pipewire;

#[cfg(all(
    any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "dragonfly",
    ),
    feature = "pulseaudio"
))]
pub mod pulse;

#[cfg(all(windows, feature = "wasapi"))]
pub mod wasapi;

#[cfg(all(
    target_arch = "wasm32",
    feature = "webaudio"
))]
pub mod webaudio;