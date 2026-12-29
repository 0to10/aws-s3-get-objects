# AWS S3 GetObjects: Terraform module

Creates the Lambda, its log group and a role that may only write to that log group.

Two permissions are up to the implementer, both shown in the example below:

- the role needs `s3:ListBucket` on the bucket and `s3:GetObject` on the objects;
- API Gateway needs permission to invoke the function.

### Binary

Build the binary as described in the [main README](../README.md#build). The module zips it
while planning, so run plan and apply in the same working directory.

### Required variables

| Variable | Type | Description |
|---|---|---|
| `binary_path` | string | Path to the built binary; the file must be named `bootstrap` |

### Options

| Option | Type | Default | Description |
|---|---|---|---|
| `function_name` | string | `"s3-get-objects"` | Name of the function, its role and its log group |
| `memory_size` | number | `256` | Memory in MB; Lambda assigns CPU in proportion to it |
| `timeout` | number | `10` | Time in seconds the function may run |
| `log_retention_days` | number | `30` | Number of days the logs are kept |
| `tags` | map(string) | `{}` | Tags for every resource that supports them |

### Outputs

| Output | Description |
|---|---|
| `invoke_arn` | ARN to use as the `uri` of an API Gateway integration |
| `function_arn` | ARN of the function |
| `function_name` | Name of the function |
| `role_name` | Name of the function's role, for attaching the S3 permissions |

### Use in API Gateway

This example serves the JSON files under `<domain>/.well-known/` at `/{domain}/files`.

`main.tf`:

```hcl
module "s3_get_objects" {
  source = "./aws-s3-get-objects/terraform"

  binary_path = "./aws-s3-get-objects/target/x86_64-unknown-linux-musl/release/bootstrap"
}

data "aws_iam_policy_document" "s3" {
  statement {
    actions   = ["s3:ListBucket"]
    resources = ["arn:aws:s3:::example-bucket"]

    condition {
      test     = "StringLike"
      variable = "s3:prefix"
      values   = ["*/.well-known/*"]
    }
  }

  statement {
    actions   = ["s3:GetObject"]
    resources = ["arn:aws:s3:::example-bucket/*/.well-known/*"]
  }
}

resource "aws_iam_role_policy" "s3" {
  name   = "s3"
  role   = module.s3_get_objects.role_name
  policy = data.aws_iam_policy_document.s3.json
}

resource "aws_lambda_permission" "api_gateway" {
  action        = "lambda:InvokeFunction"
  function_name = module.s3_get_objects.function_name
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
  /{domain}/files:
    get:
      parameters:
        - name: domain
          in: path
          required: true
          schema:
            type: string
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
              "prefix": "$util.escapeJavaScript($input.params('domain')).replaceAll("\\'", "'")/.well-known/",
              "path": "$context.path",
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

Keep the `$util.escapeJavaScript` calls: without them a caller can rewrite the request, and
read objects under another prefix.
