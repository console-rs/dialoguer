use dialoguer::Editor;

fn main() {
    if let Some(rv) = Editor::default().edit("Enter a commit message").unwrap() {
        println!("Your message:");
        println!("{}", rv);
    } else {
        println!("Abort!");
    }
}
