# aws-s3-get-objects

A Lambda that returns the objects under an S3 prefix, including their contents.

### Request

```json
{
  "bucket": "example-bucket",
  "prefix": "example.com/.well-known/",
  "options": {
    "resource_name": "objects",
    "omit_exact_prefix_match": true
  }
}
```

`options` is optional; the values shown are the defaults.

### Response

```json
{
  "objects": [
    {
      "key": "example.com/.well-known/security.txt",
      "size": 37,
      "last_modified": "2026-01-01T00:00:00Z",
      "content": "Contact: mailto:security@example.com\n"
    }
  ]
}
```

The function fails, rather than returning a partial list, when:

- the prefix cannot be listed or an object cannot be read;
- an object is not UTF-8 text;
- the objects together exceed 5 MiB.

### Permissions

- `s3:ListBucket` on the bucket
- `s3:GetObject` on the objects

### Test

```shell
cargo test
```

### Build

Requires `ziglang`, `cargo-zigbuild` and the `x86_64-unknown-linux-musl` target.

```shell
cargo zigbuild --release --target x86_64-unknown-linux-musl
```
