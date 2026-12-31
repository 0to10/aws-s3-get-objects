# AWS S3 GetObjects

A Lambda that returns the contents of the JSON objects directly under an S3 prefix, in pages.
Objects in nested folders are excluded.

### Quick start

Add the module to your Terraform project, with the location of the release as `source`:

```hcl
module "s3_get_objects" {
  source = "s3::https://s3.eu-west-1.amazonaws.com/example-releases/aws-s3-get-objects/1.2.3/aws-s3-get-objects-1.2.3.zip"

  architecture = "arm64"
}
```

`terraform init` downloads and unpacks the release. It holds the Terraform module and the
binaries for `x86_64` and `arm64`, so there is nothing to build. See [Source](#source) for the
other ways to refer to the module.

The function still needs permission to read your bucket, and API Gateway to invoke the
function; see [Use in API Gateway](#use-in-api-gateway) for a complete example.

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
    "page_size": 100,
    "defaults": { "status": "draft" }
  }
}
```

#### Request parameters

| Parameter | Type | Required | Description |
|---|---|---|---|
| `bucket` | string | yes | Bucket to read from |
| `prefix` | string | yes | Prefix the objects are listed under; end a folder with `/` |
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
| `defaults` | object | `{}` | Fields added to every object that lacks them; see below |

`defaults` only looks at top-level fields: nested objects are not merged, and a stored `null` is
kept. Items that are not objects, such as arrays, are returned unchanged.

### Response

```json
{
  "objects": [
    { "name": "Example", "version": 2, "status": "draft" }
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

### Response (errors)

```json
{
  "errorType": "InvalidRequest",
  "errorMessage": "invalid request: page_size 201 is not between 1 and 200"
}
```

#### Response codes

The function does not set these codes itself. Apart from 504, API Gateway returns 200 for every
error until integration responses map `errorMessage` to a code. The recommended mapping is:

| Code | Error type | Reason |
|---|---|---|
| 200 | | The page was returned, even if it holds no items |
| 400 | `InvalidRequest` | A parameter is missing, has the wrong type or is out of range |
| 500 | `ObjectsUnavailable` | The objects could not be listed or read |
| 500 | `PageTooLarge` | The first round exceeds 5 MiB |
| 504 | | The function did not finish within the integration timeout |

### Known limitations

- Only objects that contain valid JSON can be returned; others are left out without notice.
- A page is not guaranteed to be full. The function lists and reads objects in at most
  3 rounds, so a page can hold fewer items than `page_size`, or none, while `next`
  is set.
- Nested folders are excluded, but each one takes the place of an object while a page is
  filled. Many of them next to the objects lead to short pages.
- A page cannot cover more than 5 MiB of objects, including those left out. The full size of
  `defaults` counts for every object, also when it has the fields already. The page ends early
  when a second or third round would exceed the limit.
- S3 Multi-Region Access Points are not supported: a request that passes one as `bucket` fails.

### Security

The function trusts its request and the objects it reads. The following is up to the
implementer.

**Only write valid JSON.** Have a mechanism in place that validates objects before they are
written to the bucket, such as a check in the application or pipeline that uploads them. The
function leaves out invalid objects without notice, so a broken object goes missing from the
response rather than causing an error.

**Keep objects small compared to the page size.** The objects listed for a page may total
5 MiB, which is about 52 KB per object with a `page_size` of 100, and 26 KB with 200. When the
first round exceeds that, or holds an object that cannot be read, such as an archived one, the
request fails every time, and callers cannot page past it. Limit the size of the objects that
are written, or lower `page_size`.

**Hardcode `bucket` and `prefix`.** The function reads whatever the request names, as far as its
role allows. Set both in the API Gateway template rather than taking them from the caller: a
caller who controls part of the prefix can reach other folders, for instance with an encoded
slash (`%2F`). Limit the role to the same bucket and prefix.

**Sanitise every request parameter.** API Gateway inserts values into the request template as
they are, so a quote in a value can add or replace parameters. Pass each value that comes from
the caller, including `path` and `cursor`, through `$util.escapeJavaScript`, as the
[example](#use-in-api-gateway) does.

### Permissions

- `s3:ListBucket` on the bucket
- `s3:GetObject` on the objects

### Build

Only needed when working from the repository; a release contains both binaries.

```shell
# Install dependencies
pip3 install ziglang
cargo install cargo-zigbuild
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl

# Build
./build.sh x86_64
./build.sh arm64
```

The binaries are stored in `bin/x86_64/bootstrap` and `bin/arm64/bootstrap`. Only the one for
the `architecture` in the [module options](#module-options) is needed.

### Test

The tests are part of the repository, not of a release.

```shell
cargo test
```

### Terraform

The repository and its releases are a Terraform module. It creates the Lambda, its log group and a role that may only write to that log group.

Two permissions are up to the implementer, both shown in the example below:

- the role needs the S3 [permissions](#permissions);
- API Gateway needs permission to invoke the function.

The module zips the binary while planning, so run plan and apply in the same working directory.

#### Source

| `source` | Binary |
|---|---|
| `s3::https://…/aws-s3-get-objects-1.2.3.zip` | Included; `terraform init` needs AWS credentials with `s3:GetObject` on the file |
| `https://…/aws-s3-get-objects-1.2.3.zip` | Included; the file must be readable without AWS credentials |
| Relative path to a clone | [Build](#build) it first |
| Git URL | [Build](#build) it elsewhere and set `binary_path`; the repository does not contain it |

To upgrade, change the version in the URL and run `terraform init` again. The `version` argument
of a module block only works with a registry.

#### Module options

| Option | Type | Default | Description |
|---|---|---|---|
| `binary_path` | string | `bin/<architecture>/bootstrap` in the module's folder | Path to a binary of your own; the file must be named `bootstrap` |
| `function_name` | string | `"s3-get-objects"` | Name of the function, its role and its log group |
| `architecture` | string | `"x86_64"` | `x86_64` or `arm64`; a binary set with `binary_path` must be built for it |
| `publish` | bool | `false` | Publishes a version on every change and points the alias `live` at it |
| `memory_size` | number | `256` | Memory in MB; Lambda assigns CPU in proportion to it |
| `timeout` | number | `10` | Time in seconds the function may run |
| `log_retention_days` | number | `30` | Number of days the logs are kept |
| `tags` | map(string) | `{}` | Tags for every resource that supports them |

#### Module outputs

| Output | Description |
|---|---|
| `invoke_arn` | ARN to use as the `uri` of an API Gateway integration; that of the alias when `publish` is `true` |
| `function_arn` | ARN of the function |
| `function_name` | Name of the function |
| `version` | Latest published version, or `$LATEST` when `publish` is `false` |
| `alias_name` | Name of the alias, or `null` when `publish` is `false`; use it as the `qualifier` of the invoke permission |
| `role_name` | Name of the function's role, for attaching the S3 permissions |

#### Use in API Gateway

This example serves the JSON files under `some/prefix/path/` at `/important/files`.

`main.tf`:

```hcl
module "s3_get_objects" {
  source = "s3::https://s3.eu-west-1.amazonaws.com/example-releases/aws-s3-get-objects/1.2.3/aws-s3-get-objects-1.2.3.zip"
}

resource "aws_iam_role_policy" "s3" {
  name = "s3"
  role = module.s3_get_objects.role_name

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Effect   = "Allow"
        Action   = "s3:ListBucket"
        Resource = "arn:aws:s3:::example-bucket"
        Condition = {
          StringEquals = {
            "aws:ResourceAccount" = "123456789012"
            "s3:prefix"           = "some/prefix/path/"
          }
        }
      },
      {
        Effect   = "Allow"
        Action   = "s3:GetObject"
        Resource = "arn:aws:s3:::example-bucket/some/prefix/path/*"
        Condition = {
          StringEquals = { "aws:ResourceAccount" = "123456789012" }
        }
      },
    ]
  })
}

resource "aws_lambda_permission" "api_gateway" {
  action        = "lambda:InvokeFunction"
  function_name = module.s3_get_objects.function_name
  qualifier     = module.s3_get_objects.alias_name
  principal     = "apigateway.amazonaws.com"
  source_arn    = "${aws_api_gateway_rest_api.this.execution_arn}/*/*"
}

resource "aws_api_gateway_rest_api" "this" {
  name = "example"

  body = templatefile("${path.module}/openapi.yaml", {
    bucket                    = "example-bucket"
    s3_get_objects_invoke_arn = module.s3_get_objects.invoke_arn
  })
}

resource "aws_api_gateway_deployment" "this" {
  rest_api_id = aws_api_gateway_rest_api.this.id

  triggers = {
    body = sha1(aws_api_gateway_rest_api.this.body)
  }

  lifecycle {
    create_before_destroy = true
  }
}

resource "aws_api_gateway_stage" "this" {
  rest_api_id   = aws_api_gateway_rest_api.this.id
  deployment_id = aws_api_gateway_deployment.this.id
  stage_name    = "live"
}
```

`openapi.yaml`:

```yaml
openapi: "3.0.1"
info:
  title: example
  version: "1.0"
paths:
  /important/files:
    get:
      parameters:
        - name: cursor
          in: query
          schema:
            type: string
      responses:
        "200":
          description: The page
        "400":
          description: The request is invalid
        "500":
          description: The objects could not be returned
      x-amazon-apigateway-integration:
        type: aws
        httpMethod: POST
        uri: "${s3_get_objects_invoke_arn}"
        timeoutInMillis: 10000
        passthroughBehavior: never
        requestTemplates:
          application/json: |
            {
              "bucket": "${bucket}",
              "prefix": "some/prefix/path/",
              "path": "$util.escapeJavaScript($context.path).replaceAll("\\'", "'")",
              "cursor": "$util.escapeJavaScript($input.params('cursor')).replaceAll("\\'", "'")",
              "options": {
                "page_size": 100
              }
            }
        responses:
          default:
            statusCode: "200"
          'invalid request:.*':
            statusCode: "400"
          '(?!invalid request:)(.|\n)+':
            statusCode: "500"
```

Keep the `$util.escapeJavaScript` calls; see [Security](#security).
