use sf_plugin_windows::windows_audio::WindowsAudio;
use sf_plugin_windows::worker;

fn main() -> std::io::Result<()> {
    worker::serve(WindowsAudio::open)
}
