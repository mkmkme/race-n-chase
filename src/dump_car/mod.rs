use main_error::MainResult;

pub fn run(path: &str) -> MainResult {
    println!("path is {:?}", path);
    Ok(())
}
