use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    // Vercel and most container hosts say which port to listen on in PORT.
    if let Ok(port) = std::env::var("PORT")
        && std::env::var_os("SERVER_PORT").is_none()
    {
        // SAFETY: nothing else runs yet; the runtime starts inside `run`.
        unsafe { std::env::set_var("SERVER_PORT", port) };
    }
    app::configure().run()
}
