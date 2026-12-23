#![deny(dead_code)]
/// Macros used for nested struct definition : []
/// Struct with prefix 'test', default_prefix: ''
pub struct TestServerOptions {
    pub test_url: String,
    pub test_test_url: String,
}
/// Fields with prefix: [url,test_url]
impl TestServerOptions {
    fn url(&self) -> &str {
        &self.test_url
    }
    fn url_len(&self) -> usize {
        self.url().len() + self.test_test_url.len()
    }
    fn is_empty(&self) -> bool {
        self.url_len() == 0
    }
    fn is_url(&self, value: Option<&str>) -> bool {
        #[allow(non_exhaustive_omitted_patterns)]
        match value {
            Some(value) if value == self.test_url => true,
            _ => false,
        }
    }
    fn describe(&self) -> String {
        ::alloc::__export::must_use({
            ::alloc::fmt::format(format_args!("self.url is {0}", self.test_url))
        })
    }
}
fn main() {}
