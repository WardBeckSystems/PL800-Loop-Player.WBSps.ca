// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The build step: writes the endpoint catalogue of this plugin (wbs_plugin::endpoints!() reads it).
//!
//! Why: the Tap lists the endpoints of each plugin from this catalogue.

/// Runs the endpoint catalogue builder.
fn main() {
    wbs_plugin_build::endpoints();
}
