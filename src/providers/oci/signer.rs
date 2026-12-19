//! OCI HTTP request signing (draft-cavage HTTP signatures, rsa-sha256).
//! Mirrors oci-go-sdk `common/http_signer.go` for requests with a body.

use aws_lc_rs::{
    digest::{SHA256, digest},
    rand::SystemRandom,
    signature::{RSA_PKCS1_SHA256, RsaKeyPair},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, DATE, HeaderMap, HeaderValue};

use crate::error::{CarbemError, Result};

use super::models::OciConfig;

const SIGNED_HEADERS: &str =
    "date (request-target) host content-length content-type x-content-sha256";

pub(super) struct OciSigner {
    key_id: String,
    key_pair: RsaKeyPair,
}

// Manual impl: never print key material
impl std::fmt::Debug for OciSigner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OciSigner")
            .field("key_id", &self.key_id)
            .finish_non_exhaustive()
    }
}

impl OciSigner {
    pub(super) fn new(config: &OciConfig) -> Result<Self> {
        Ok(Self {
            key_id: format!(
                "{}/{}/{}",
                config.tenancy_id, config.user_id, config.fingerprint
            ),
            key_pair: parse_private_key(&config.private_key)?,
        })
    }

    // Headers for a signed JSON POST; `date` is an RFC 7231 HTTP date
    pub(super) fn sign_post(
        &self,
        host: &str,
        path_and_query: &str,
        body: &[u8],
        date: &str,
    ) -> Result<HeaderMap> {
        let content_sha256 = STANDARD.encode(digest(&SHA256, body));
        let content_length = body.len().to_string();
        let signing_string = format!(
            "date: {date}\n(request-target): post {path_and_query}\nhost: {host}\n\
             content-length: {content_length}\ncontent-type: application/json\n\
             x-content-sha256: {content_sha256}"
        );

        let mut signature = vec![0; self.key_pair.public_modulus_len()];
        self.key_pair
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                signing_string.as_bytes(),
                &mut signature,
            )
            .map_err(|_| CarbemError::Auth("Failed to sign OCI request".to_string()))?;

        let authorization = format!(
            "Signature version=\"1\",headers=\"{}\",keyId=\"{}\",algorithm=\"rsa-sha256\",signature=\"{}\"",
            SIGNED_HEADERS,
            self.key_id,
            STANDARD.encode(&signature)
        );

        let header = |v: &str| {
            HeaderValue::from_str(v)
                .map_err(|e| CarbemError::Config(format!("Invalid OCI header value: {}", e)))
        };
        let mut headers = HeaderMap::new();
        headers.insert(DATE, header(date)?);
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(CONTENT_LENGTH, header(&content_length)?);
        headers.insert("x-content-sha256", header(&content_sha256)?);
        headers.insert(AUTHORIZATION, header(&authorization)?);
        Ok(headers)
    }
}

// Parse an unencrypted RSA key from PEM (PKCS#8 "PRIVATE KEY" or PKCS#1 "RSA PRIVATE KEY")
fn parse_private_key(pem: &str) -> Result<RsaKeyPair> {
    let invalid = |msg: &str| CarbemError::Config(format!("Invalid OCI private key: {}", msg));

    let begin = pem
        .find("-----BEGIN ")
        .ok_or_else(|| invalid("no PEM header"))?;
    let rest = &pem[begin + "-----BEGIN ".len()..];
    let label_end = rest
        .find("-----")
        .ok_or_else(|| invalid("bad PEM header"))?;
    let label = &rest[..label_end];
    let body_start = label_end + "-----".len();
    let end_marker = format!("-----END {}-----", label);
    let body_end = rest
        .find(&end_marker)
        .ok_or_else(|| invalid("no PEM footer"))?;

    let b64: String = rest[body_start..body_end]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let der = STANDARD
        .decode(b64)
        .map_err(|_| invalid("bad base64 body"))?;

    match label {
        "PRIVATE KEY" => RsaKeyPair::from_pkcs8(&der).map_err(|e| invalid(&e.to_string())),
        "RSA PRIVATE KEY" => RsaKeyPair::from_der(&der).map_err(|e| invalid(&e.to_string())),
        "ENCRYPTED PRIVATE KEY" => Err(invalid("passphrase-protected keys are not supported")),
        other => Err(invalid(&format!("unsupported PEM type '{}'", other))),
    }
}

// PEM for a 2048-bit key generated once per test run, so no key material is committed
#[cfg(test)]
pub(super) fn test_private_key_pem() -> &'static str {
    use aws_lc_rs::{encoding::AsDer, rsa::KeySize};
    static PEM: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PEM.get_or_init(|| {
        let der = RsaKeyPair::generate(KeySize::Rsa2048)
            .unwrap()
            .as_der()
            .unwrap();
        format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            STANDARD.encode(der.as_ref())
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::{KeyPair, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};

    fn signer() -> OciSigner {
        OciSigner::new(&OciConfig {
            tenancy_id: "ocid1.tenancy.oc1..t".to_string(),
            user_id: "ocid1.user.oc1..u".to_string(),
            fingerprint: "aa:bb".to_string(),
            private_key: test_private_key_pem().to_string(),
            region: "us-ashburn-1".to_string(),
        })
        .unwrap()
    }

    #[test]
    fn test_sign_post_headers_and_signature_verify() {
        let signer = signer();
        let date = "Thu, 05 Jan 2014 21:31:40 GMT";
        let headers = signer
            .sign_post("usageapi.example", "/20200107/x?page=2", b"", date)
            .unwrap();

        // SHA-256 of an empty body
        assert_eq!(
            headers["x-content-sha256"],
            "47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
        );
        assert_eq!(headers[CONTENT_LENGTH], "0");
        assert_eq!(headers[DATE], date);
        assert_eq!(headers[CONTENT_TYPE], "application/json");

        let auth = headers[AUTHORIZATION].to_str().unwrap();
        assert!(auth.contains("keyId=\"ocid1.tenancy.oc1..t/ocid1.user.oc1..u/aa:bb\""));
        assert!(auth.contains(&format!("headers=\"{}\"", SIGNED_HEADERS)));
        assert!(auth.contains(",algorithm=\"rsa-sha256\","));

        let signature_b64 = auth
            .split("signature=\"")
            .nth(1)
            .unwrap()
            .trim_end_matches('"');
        let expected_signing_string = "date: Thu, 05 Jan 2014 21:31:40 GMT\n\
             (request-target): post /20200107/x?page=2\n\
             host: usageapi.example\n\
             content-length: 0\n\
             content-type: application/json\n\
             x-content-sha256: 47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
        UnparsedPublicKey::new(
            &RSA_PKCS1_2048_8192_SHA256,
            signer.key_pair.public_key().as_ref(),
        )
        .verify(
            expected_signing_string.as_bytes(),
            &STANDARD.decode(signature_b64).unwrap(),
        )
        .expect("signature must verify against the expected signing string");
    }

    #[test]
    fn test_parse_private_key_errors() {
        // Dummy PEM blocks built at runtime; "AAAA" is not key material
        let pem = |label: &str| format!("-----BEGIN {label}-----\nAAAA\n-----END {label}-----");
        for (pem, msg) in [
            ("not a key".to_string(), "no PEM header"),
            (pem("ENCRYPTED PRIVATE KEY"), "passphrase-protected"),
            (pem("PRIVATE KEY"), "Invalid OCI private key"),
        ] {
            let err = parse_private_key(&pem).unwrap_err().to_string();
            assert!(err.contains(msg), "{err}");
        }
    }

    #[test]
    fn test_debug_hides_key() {
        let output = format!("{:?}", signer());
        assert!(output.contains("key_id"));
        assert!(!output.contains("key_pair"));
    }
}
