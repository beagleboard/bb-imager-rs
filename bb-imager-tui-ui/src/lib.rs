//! TUI UI for bb-imager

pub mod board_selection;
pub mod configuration;
pub mod destination_selection;
pub mod flash_cancel;
pub mod flash_fail;
pub mod flash_success;
pub mod flashing;
pub(crate) mod helpers;
pub mod image_selection;
pub mod review;
pub(crate) mod review_inner;

#[derive(Debug)]
pub enum Message {
    Exit,
    Enter,
    Back,
    /// Start over from the first page.
    Restart,
    /// Stop the write in progress.
    Cancel,

    SearchUpdated,
}
