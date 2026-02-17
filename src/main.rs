use gtk::prelude::*;

fn main() {
    let app = gtk::Application::builder()
        .application_id("com.fuji.browser")
        .build();

    app.connect_activate(|app| {
        fuji::browser::Browser::new(app);
    });

    app.run();
}
