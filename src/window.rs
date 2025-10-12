/* window.rs
 *
 * Copyright 2025 Unknown
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

use gtk::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::thread;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::api::Api;

#[derive(Debug, Clone)]
enum Message {
    UpdateStatus(crate::api::Response),
    ShowError(String),
    ShowInfo(String),
}

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/app/drey/WarpGUI/window.ui")]
    pub struct WarpGuiWindowImp {
        // Template widgets
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub connect_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub disconnect_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub register_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub delete_button: TemplateChild<gtk::Button>,

        // Message queue for thread communication
        pub message_queue: RefCell<Option<Arc<Mutex<Vec<Message>>>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for WarpGuiWindowImp {
        const NAME: &'static str = "WarpGuiWindow";
        type Type = super::WarpGuiWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for WarpGuiWindowImp {
        fn constructed(&self) {
            self.parent_constructed();

            // Create message queue for thread communication
            let message_queue = Arc::new(Mutex::new(Vec::new()));
            *self.message_queue.borrow_mut() = Some(message_queue.clone());

            // Attach idle handler to process messages
            let obj = self.obj();
            let weak_obj: glib::WeakRef<glib::Object> = glib::WeakRef::new();
            weak_obj.set(Some(obj.upcast_ref::<glib::Object>()));
            let message_queue_clone = message_queue.clone();
            glib::idle_add_local(move || {
                let gobj = weak_obj.upgrade().unwrap();
                let obj = gobj.downcast_ref::<super::WarpGuiWindow>().unwrap();
                let mut messages = message_queue_clone.lock().unwrap();
                for msg in messages.drain(..) {
                    match msg {
                        Message::UpdateStatus(response) => {
                            obj.imp().status_label.set_text(&format!("Status: {}", response.details));
                            let is_connected = matches!(response.details.as_str(), "Connected" | "Connecting");
                            obj.imp().connect_button.set_sensitive(!is_connected);
                            obj.imp().disconnect_button.set_sensitive(is_connected);
                        }
                        Message::ShowError(error) => {
                            obj.show_error(&error);
                        }
                        Message::ShowInfo(info) => {
                            obj.show_info(&info);
                        }
                    }
                }
                glib::ControlFlow::Continue
            });

            let obj = self.obj();
            obj.setup_callbacks();
            obj.update_status();

            // Start polling thread for realtime status updates
            let api_for_polling = Api::new();
            let mq_for_polling = message_queue.clone();
            thread::spawn(move || {
                loop {
                    thread::sleep(Duration::from_secs(3));
                    if let Ok(response) = api_for_polling.status() {
                        mq_for_polling.lock().unwrap().push(Message::UpdateStatus(response));
                    }
                }
            });
        }
    }
    impl WidgetImpl for WarpGuiWindowImp {}
    impl WindowImpl for WarpGuiWindowImp {}
    impl ApplicationWindowImpl for WarpGuiWindowImp {}
    impl AdwApplicationWindowImpl for WarpGuiWindowImp {}
}

glib::wrapper! {
    pub struct WarpGuiWindow(ObjectSubclass<imp::WarpGuiWindowImp>)
        @extends gtk::Widget, gtk::Window, gtk::ApplicationWindow, adw::ApplicationWindow,        @implements gio::ActionGroup, gio::ActionMap;
}

impl WarpGuiWindow {
    pub fn new<P: IsA<gtk::Application>>(application: &P) -> Self {
        glib::Object::builder()
            .property("application", application)
            .build()
    }

    fn setup_callbacks(&self) {
        let api = Api::new();
        let message_queue = self.imp().message_queue.borrow().as_ref().unwrap().clone();

        self.imp().connect_button.connect_clicked(glib::clone!(@weak self as window, @strong message_queue => move |_| {
            let api = api.clone();
            let mq = message_queue.clone();
            thread::spawn(move || {
                match api.connect() {
                    Ok(true) => {
                        if let Ok(response) = api.status() {
                            mq.lock().unwrap().push(Message::UpdateStatus(response));
                        } else {
                            mq.lock().unwrap().push(Message::UpdateStatus(crate::api::Response::new(crate::api::StatusCode::UnknownError, "Unknown", "Unknown")));
                        }
                    }
                    Ok(false) => {
                        mq.lock().unwrap().push(Message::ShowError("Failed to connect".to_string()));
                    }
                    Err(e) => {
                        mq.lock().unwrap().push(Message::ShowError(format!("Error: {}", e)));
                    }
                }
            });
        }));

        self.imp().disconnect_button.connect_clicked(glib::clone!(@weak self as window, @strong message_queue => move |_| {
            let api = api.clone();
            let mq = message_queue.clone();
            thread::spawn(move || {
                match api.disconnect() {
                    Ok(true) => {
                        if let Ok(response) = api.status() {
                            mq.lock().unwrap().push(Message::UpdateStatus(response));
                        } else {
                            mq.lock().unwrap().push(Message::UpdateStatus(crate::api::Response::new(crate::api::StatusCode::UnknownError, "Unknown", "Unknown")));
                        }
                    }
                    Ok(false) => {
                        mq.lock().unwrap().push(Message::ShowError("Failed to disconnect".to_string()));
                    }
                    Err(e) => {
                        mq.lock().unwrap().push(Message::ShowError(format!("Error: {}", e)));
                    }
                }
            });
        }));

        self.imp().register_button.connect_clicked(glib::clone!(@weak self as window, @strong message_queue => move |_| {
            let api = api.clone();
            let mq = message_queue.clone();
            thread::spawn(move || {
                match api.register_account() {
                    Ok(_) => {
                        mq.lock().unwrap().push(Message::ShowInfo("Account registered successfully".to_string()));
                        if let Ok(response) = api.status() {
                            mq.lock().unwrap().push(Message::UpdateStatus(response));
                        } else {
                            mq.lock().unwrap().push(Message::UpdateStatus(crate::api::Response::new(crate::api::StatusCode::UnknownError, "Unknown", "Unknown")));
                        }
                    }
                    Err(e) => {
                        mq.lock().unwrap().push(Message::ShowError(format!("Registration failed: {}", e)));
                    }
                }
            });
        }));

        self.imp().delete_button.connect_clicked(glib::clone!(@weak self as window, @strong message_queue => move |_| {
            let api = api.clone();
            let mq = message_queue.clone();
            thread::spawn(move || {
                match api.delete_account() {
                    Ok(_) => {
                        mq.lock().unwrap().push(Message::ShowInfo("Account deleted successfully".to_string()));
                        if let Ok(response) = api.status() {
                            mq.lock().unwrap().push(Message::UpdateStatus(response));
                        } else {
                            mq.lock().unwrap().push(Message::UpdateStatus(crate::api::Response::new(crate::api::StatusCode::UnknownError, "Unknown", "Unknown")));
                        }
                    }
                    Err(e) => {
                        mq.lock().unwrap().push(Message::ShowError(format!("Deletion failed: {}", e)));
                    }
                }
            });
        }));
    }

    fn update_status(&self) {
        let api = Api::new();
        let mq = self.imp().message_queue.borrow().as_ref().unwrap().clone();
        thread::spawn(move || {
            match api.status() {
                Ok(response) => {
                    mq.lock().unwrap().push(Message::UpdateStatus(response));
                }
                Err(e) => {
                    mq.lock().unwrap().push(Message::ShowError(format!("Failed to get status: {}", e)));
                }
            }
        });
    }

    fn show_error(&self, message: &str) {
        let dialog = gtk::AlertDialog::builder()
            .message(message)
            .modal(true)
            .build();
        dialog.show(Some(self));
    }

    fn show_info(&self, message: &str) {
        let dialog = gtk::AlertDialog::builder()
            .message(message)
            .modal(true)
            .build();
        dialog.show(Some(self));
    }
}
