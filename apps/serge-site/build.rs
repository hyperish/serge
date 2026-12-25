//! Compiles the pages of `content/`.

fn main() {
    serge_content::Content::new()
        .forbid("production-ready")
        .build();
}
