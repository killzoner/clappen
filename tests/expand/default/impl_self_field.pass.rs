#![deny(dead_code)]

#[clappen::clappen(export = server_options)]
mod server_options {
    pub struct ServerOptions {
        pub url: String,
        pub test_url: String,
    }

    impl ServerOptions {
        fn url(&self) -> &str {
            &self.url
        }

        fn url_len(&self) -> usize {
            self.url().len() + self.test_url.len()
        }

        fn is_empty(&self) -> bool {
            self.url_len() == 0
        }

        fn is_url(&self, value: Option<&str>) -> bool {
            matches!(value, Some(value) if value == self.url)
        }

        fn describe(&self) -> String {
            format!("self.url is {}", self.url)
        }
    }
}

server_options!("test");

fn main() {}
