//! Deliberately non-networking status binary while the real engine is absent.
fn main() {
    let controller = veyra_engine::Controller::default();
    println!("Veyra — development foundation; no networking is implemented.");
    println!("State: {:?}. Traffic is not protected.", controller.state());
}
