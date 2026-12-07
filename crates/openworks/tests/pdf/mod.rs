use openworks::Response;

/// The PDF bytes of a `data:application/pdf;base64,` answer.
pub fn pdf(response: Response) -> Vec<u8> {
    let body = crate::memory::ok(response);
    let encoded = body.strip_prefix("data:application/pdf;base64,").unwrap();
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let sextets: Vec<u32> = encoded
        .bytes()
        .filter(|&byte| byte != b'=')
        .map(|byte| u32::try_from(digits.iter().position(|&digit| digit == byte).unwrap()).unwrap())
        .collect();
    let mut bytes = Vec::new();
    for chunk in sextets.chunks(4) {
        let joined = chunk.iter().fold(0, |joined, sextet| joined << 6 | sextet) << (6 * (4 - chunk.len()));
        bytes.extend(&joined.to_be_bytes()[1..chunk.len()]);
    }
    bytes
}
