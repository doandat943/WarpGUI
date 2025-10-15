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
use gtk::glib::SendWeakRef;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::sync::Arc;
use std::time::Duration;

use crate::api::Api;

#[derive(Debug, Clone)]
pub(self) enum Message {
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
        pub account_type_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub toggle_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub privacy_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub register_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub delete_button: TemplateChild<gtk::Button>,

        // Weak reference to this window that can be sent across threads
        pub(super) weak_self: RefCell<Option<SendWeakRef<super::WarpGuiWindow>>>,
        // Track whether the window is still alive for background threads
        pub(super) alive_flag: Arc<AtomicBool>,
        // Store current connection state
        pub(super) is_connected: RefCell<bool>,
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

            let obj = self.obj();
            *self.weak_self.borrow_mut() = Some(obj.downgrade().into());
            self.alive_flag.store(true, Ordering::Release);

            let obj = self.obj();
            obj.setup_callbacks();
            obj.update_status();

            // Start polling thread for realtime status updates
            let api_for_polling = Api::new();
            let dispatcher = self
                .weak_self
                .borrow()
                .as_ref()
                .expect("Window weak ref not initialized")
                .clone();
            let alive = self.alive_flag.clone();
            thread::spawn(move || loop {
                if !alive.load(Ordering::Acquire) {
                    break;
                }

                thread::sleep(Duration::from_secs(3));

                if !alive.load(Ordering::Acquire) {
                    break;
                }

                if let Ok(response) = api_for_polling.status() {
                    dispatch_message(&dispatcher, Message::UpdateStatus(response));
                }
            });
        }
    }
    impl WidgetImpl for WarpGuiWindowImp {}
    impl WindowImpl for WarpGuiWindowImp {}
    impl ApplicationWindowImpl for WarpGuiWindowImp {}
    impl AdwApplicationWindowImpl for WarpGuiWindowImp {}
}

impl Drop for imp::WarpGuiWindowImp {
    fn drop(&mut self) {
        self.alive_flag.store(false, Ordering::Release);
        self.weak_self.get_mut().take();
    }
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

    fn dispatcher(&self) -> SendWeakRef<Self> {
        self.imp()
            .weak_self
            .borrow()
            .as_ref()
            .expect("Message dispatcher not initialized")
            .clone()
    }

    fn handle_message(&self, message: Message) {
        match message {
            Message::UpdateStatus(response) => self.update_ui_from_status(&response),
            Message::ShowError(error) => self.show_error(&error),
            Message::ShowInfo(info) => self.show_info(&info),
        }
    }

    fn setup_callbacks(&self) {
        let api = Api::new();
        let dispatcher = self.dispatcher();
        let alive_flag = self.imp().alive_flag.clone();

        // Toggle button for connect/disconnect
        let dispatcher_toggle = dispatcher.clone();
        let alive_toggle = alive_flag.clone();
        self.imp().toggle_button.connect_clicked(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| {
                let is_connected = *window.imp().is_connected.borrow();
                let api = api.clone();
                let dispatcher = dispatcher_toggle.clone();
                let alive = alive_toggle.clone();

                thread::spawn(move || {
                    if !alive.load(Ordering::Acquire) {
                        return;
                    }

                    if is_connected {
                        // Disconnect
                        match api.disconnect() {
                            Ok(true) => {
                                if let Ok(response) = api.status() {
                                    if alive.load(Ordering::Acquire) {
                                        dispatch_message(
                                            &dispatcher,
                                            Message::UpdateStatus(response),
                                        );
                                    }
                                }
                            }
                            Ok(false) => {
                                if alive.load(Ordering::Acquire) {
                                    dispatch_message(
                                        &dispatcher,
                                        Message::ShowError("Failed to disconnect".to_string()),
                                    );
                                }
                            }
                            Err(e) => {
                                if alive.load(Ordering::Acquire) {
                                    dispatch_message(
                                        &dispatcher,
                                        Message::ShowError(format!("Error: {}", e)),
                                    );
                                }
                            }
                        }
                    } else {
                        // Connect
                        match api.connect() {
                            Ok(true) => {
                                if let Ok(response) = api.status() {
                                    if alive.load(Ordering::Acquire) {
                                        dispatch_message(
                                            &dispatcher,
                                            Message::UpdateStatus(response),
                                        );
                                    }
                                }
                            }
                            Ok(false) => {
                                if alive.load(Ordering::Acquire) {
                                    dispatch_message(
                                        &dispatcher,
                                        Message::ShowError("Failed to connect".to_string()),
                                    );
                                }
                            }
                            Err(e) => {
                                if alive.load(Ordering::Acquire) {
                                    dispatch_message(
                                        &dispatcher,
                                        Message::ShowError(format!("Error: {}", e)),
                                    );
                                }
                            }
                        }
                    }
                });
            }
        ));

        let dispatcher_register = dispatcher.clone();
        let alive_register = alive_flag.clone();
        self.imp().register_button.connect_clicked(move |_| {
            let api = api.clone();
            let dispatcher = dispatcher_register.clone();
            let alive = alive_register.clone();
            thread::spawn(move || {
                if !alive.load(Ordering::Acquire) {
                    return;
                }

                match api.register_account() {
                    Ok(_) => {
                        if alive.load(Ordering::Acquire) {
                            dispatch_message(
                                &dispatcher,
                                Message::ShowInfo("Account registered successfully".to_string()),
                            );
                        }
                        if let Ok(response) = api.status() {
                            if alive.load(Ordering::Acquire) {
                                dispatch_message(&dispatcher, Message::UpdateStatus(response));
                            }
                        }
                    }
                    Err(e) => {
                        if alive.load(Ordering::Acquire) {
                            dispatch_message(
                                &dispatcher,
                                Message::ShowError(format!("Registration failed: {}", e)),
                            );
                        }
                    }
                }
            });
        });

        let dispatcher_delete = dispatcher.clone();
        let alive_delete = alive_flag.clone();
        self.imp().delete_button.connect_clicked(move |_| {
            let api = api.clone();
            let dispatcher = dispatcher_delete.clone();
            let alive = alive_delete.clone();
            thread::spawn(move || {
                if !alive.load(Ordering::Acquire) {
                    return;
                }

                match api.delete_account() {
                    Ok(_) => {
                        if alive.load(Ordering::Acquire) {
                            dispatch_message(
                                &dispatcher,
                                Message::ShowInfo("Account deleted successfully".to_string()),
                            );
                        }
                        if let Ok(response) = api.status() {
                            if alive.load(Ordering::Acquire) {
                                dispatch_message(&dispatcher, Message::UpdateStatus(response));
                            }
                        }
                    }
                    Err(e) => {
                        if alive.load(Ordering::Acquire) {
                            dispatch_message(
                                &dispatcher,
                                Message::ShowError(format!("Deletion failed: {}", e)),
                            );
                        }
                    }
                }
            });
        });
    }

    fn update_status(&self) {
        let api = Api::new();
        let dispatcher = self.dispatcher();
        let alive = self.imp().alive_flag.clone();
        thread::spawn(move || {
            if !alive.load(Ordering::Acquire) {
                return;
            }

            match api.status() {
                Ok(response) => {
                    if alive.load(Ordering::Acquire) {
                        dispatch_message(&dispatcher, Message::UpdateStatus(response));
                    }
                }
                Err(e) => {
                    if alive.load(Ordering::Acquire) {
                        dispatch_message(
                            &dispatcher,
                            Message::ShowError(format!("Failed to get status: {}", e)),
                        );
                    }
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

    fn update_ui_from_status(&self, response: &crate::api::Response) {
        let status_text = &response.details;
        let is_connected = status_text == "Connected";
        let is_connecting = status_text == "Connecting";

        *self.imp().is_connected.borrow_mut() = is_connected;

        // Update status label
        self.imp().status_label.set_text(status_text);

        // Update privacy label
        if is_connected {
            self.imp().privacy_label.set_markup("Your internet is <b>private</b>");
            self.imp().privacy_label.remove_css_class("status-disconnected");
            self.imp().privacy_label.remove_css_class("status-connecting");
            self.imp().privacy_label.add_css_class("status-connected");
        } else if is_connecting {
            self.imp().privacy_label.set_text("Securing your connection...");
            self.imp().privacy_label.remove_css_class("status-disconnected");
            self.imp().privacy_label.remove_css_class("status-connected");
            self.imp().privacy_label.add_css_class("status-connecting");
        } else {
            self.imp().privacy_label.set_markup("Your internet is <b>not private</b>");
            self.imp().privacy_label.remove_css_class("status-connected");
            self.imp().privacy_label.remove_css_class("status-connecting");
            self.imp().privacy_label.add_css_class("status-disconnected");
        }

        // Update toggle button style
        if is_connected {
            self.imp().toggle_button.add_css_class("toggle-active");
            self.imp().status_label.add_css_class("status-connected");
            self.imp().status_label.remove_css_class("status-disconnected");
            self.imp().status_label.remove_css_class("status-connecting");
        } else if is_connecting {
            self.imp().toggle_button.remove_css_class("toggle-active");
            self.imp().status_label.add_css_class("status-connecting");
            self.imp().status_label.remove_css_class("status-connected");
            self.imp().status_label.remove_css_class("status-disconnected");
        } else {
            self.imp().toggle_button.remove_css_class("toggle-active");
            self.imp().status_label.add_css_class("status-disconnected");
            self.imp().status_label.remove_css_class("status-connected");
            self.imp().status_label.remove_css_class("status-connecting");
        }

        // Update account type label based on response (if available)
        // This would need parsing from warp-cli output
        // For now, we'll keep it as WARP
    }
}

fn dispatch_message(target: &SendWeakRef<WarpGuiWindow>, message: Message) {
    let target = target.clone();
    glib::MainContext::default().invoke(move || {
        if let Some(window) = target.upgrade() {
            window.handle_message(message);
        }
    });
}
