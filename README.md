# aws-s3-get-objects

A Lambda that returns the contents of the JSON objects under an S3 prefix, in pages.

### Request

```json
{
  "bucket": "example-bucket",
  "prefix": "example.com/files/",
  "path": "/example.com/files",
  "cursor": "",
  "options": {
    "resource_name": "objects",
    "omit_exact_prefix_match": true
  }
}
```

`path` is the path the links are built from. `cursor` is optional and selects a page; leave
it out or empty for the first one. `options` is optional; the values shown are the defaults.

### Response

```json
{
  "_links": {
    "self": { "href": "/example.com/files" },
    "next": { "href": "/example.com/files?cursor=a%2Bb%3D", "cursor": "a+b=" }
  },
  "objects": [
    { "name": "Example", "version": 2 }
  ]
}
```

`next` is `null` on the last page. A page covers 100 S3 objects. Objects that do not contain
valid JSON are discarded, so a page can hold fewer items, or none, while `next` is set.

The function fails, rather than returning a partial page, when:

- the prefix cannot be listed or an object cannot be read;
- the objects on the page together exceed 5 MiB.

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
