# AWS S3 GetObjects

A Lambda that returns the contents of the JSON objects under an S3 prefix, in pages.

### Request

```json
{
  "bucket": "example-bucket",
  "prefix": "some/prefix/path/",
  "path": "/important/files",
  "cursor": "",
  "options": {
    "resource_name": "objects",
    "omit_exact_prefix_match": true,
    "page_size": 100
  }
}
```

`path` is the path the links are built from. `cursor` is optional and selects a page; leave
it out or empty for the first one. `options` is optional; the values shown are the defaults.
`page_size` is the maximum number of items on a page, from 1 to 200.

### Response

```json
{
  "objects": [
    { "name": "Example", "version": 2 }
  ],
  "_links": {
    "self": { "href": "/important/files" },
    "next": { "href": "/important/files?cursor=a%2Bb%3D", "cursor": "a+b=" }
  },
  "count": 1
}
```

`count` is the number of items on this page. `next` is `null` on the last page.

Objects that do not contain valid JSON are discarded. The function lists and reads further
objects to fill the page, in at most 3 rounds, and then returns what it has. A page can
therefore still hold fewer items, or none, while `next` is set.

The objects read for one page may total 5 MiB. A later round that would exceed that is left
to the next page.

The function fails, rather than returning a partial page, when:

- `page_size` is outside 1 to 200;
- the prefix cannot be listed or an object cannot be read;
- the objects in the first round together exceed 5 MiB.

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
