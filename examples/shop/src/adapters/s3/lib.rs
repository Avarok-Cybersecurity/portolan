//! The object store on S3. The only module allowed to name the AWS SDK.

use aws_sdk_s3::Client;

pub struct S3 {
    pub client: Client,
    /// From the profile's `params.bucket`; never written here.
    pub bucket: String,
}
