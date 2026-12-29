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

#### Request parameters

| Parameter | Type | Required | Description |
|---|---|---|---|
| `bucket` | string | yes | Bucket to read from |
| `prefix` | string | yes | Prefix the objects are listed under |
| `path` | string | yes | Path the links are built from |
| `cursor` | string | no | Selects a page; leave it out or empty for the first page |
| `options` | object | no | See [Options](#options) |

#### Options

All parameters of the Options object are optional.

| Option | Type | Default | Description |
|---|---|---|---|
| `resource_name` | string | `"objects"` | Name of the list in the response |
| `omit_exact_prefix_match` | boolean | `true` | Leaves out an object whose key equals the prefix |
| `page_size` | integer | `100` | Maximum number of items on a page, from 1 to 200 |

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

#### Response parameters

| Parameter | Type | Nullable | Description |
|---|---|---|---|
| `objects` | array | no | Parsed contents of the objects; named by `resource_name` in [Options](#options) |
| `_links.self.href` | string | no | Path of this page |
| `_links.next` | object | yes | `null` on the last page |
| `_links.next.href` | string | no | Path of the next page, with the cursor URL-encoded |
| `_links.next.cursor` | string | no | Cursor of the next page, not encoded |
| `count` | integer | no | Number of items on this page |

The function fails, rather than returning a partial page, when:

- `page_size` is outside 1 to 200;
- the prefix cannot be listed or an object cannot be read;
- the objects in the first round together exceed 5 MiB.

### Response (errors)

```json
{
  "errorType": "alloc::boxed::Box<dyn core::error::Error + core::marker::Send + core::marker::Sync>",
  "errorMessage": "page_size 201 is not between 1 and 200"
}
```

#### Response codes

The function does not set these codes itself. Apart from 504, API Gateway returns 200 for every
error until integration responses map `errorMessage` to a code. The recommended mapping is:

| Code | Reason |
|---|---|
| 200 | The page was returned, even if it holds no items |
| 400 | The request is invalid: a parameter is missing, has the wrong type or is out of range |
| 500 | The objects could not be listed or read, or the first round exceeds 5 MiB |
| 504 | The function did not finish within the integration timeout |

### Known limitations

- Only objects that contain valid JSON can be returned; others are left out without notice.
- A page is not guaranteed to be full. The function lists and reads objects in at most
  3 rounds, so a page can hold fewer items than `page_size`, or none, while `next`
  is set.
- A page cannot cover more than 5 MiB of objects, including those left out. It ends early when
  a second or third round would exceed that.

### Permissions

- `s3:ListBucket` on the bucket
- `s3:GetObject` on the objects

### Build

```shell
# Install dependencies
pip3 install ziglang
cargo install cargo-zigbuild
rustup target add x86_64-unknown-linux-musl

# Build
cargo zigbuild --release --target x86_64-unknown-linux-musl
```

### Test

```shell
cargo test
```
