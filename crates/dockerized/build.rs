use ere_util_build::{get_docker_image_tag, workspace};

fn main() {
    println!(
        "cargo:rustc-env=DOCKER_IMAGE_TAG={}",
        get_docker_image_tag()
    );

    if let Some(dot_git) =
        workspace().and_then(|workspace| workspace.join(".git").canonicalize().ok())
    {
        for dir in ["HEAD", "refs", "packed-refs"] {
            if dot_git.join(dir).exists() {
                println!("cargo:rerun-if-changed={}", dot_git.join(dir).display());
            }
        }
    }
}
