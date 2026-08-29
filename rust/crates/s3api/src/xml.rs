//! XML helpers for S3 responses
pub fn wrap_list_buckets(buckets: &[(&str, &str)]) -> String {
    let items: String = buckets
        .iter()
        .map(|(name, created)| format!("<Bucket><Name>{name}</Name><CreationDate>{created}</CreationDate></Bucket>"))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ListAllMyBucketsResult><Owner><ID>admin</ID><DisplayName>admin</DisplayName></Owner><Buckets>{items}</Buckets></ListAllMyBucketsResult>"#
    )
}

pub fn s3_error(code: &str, message: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>{code}</Code><Message>{message}</Message></Error>")
}
