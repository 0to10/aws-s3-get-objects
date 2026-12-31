# AWS S3 GetObjects

A Terraform module for a Lambda that returns the contents of the JSON objects directly under an
S3 prefix, in pages. This release contains everything it needs; there is nothing to build.

| File | Contents |
|---|---|
| `*.tf` | The Terraform module |
| `bin/x86_64/bootstrap` | The binary for `x86_64` |
| `bin/arm64/bootstrap` | The binary for `arm64` |

### Use

Add the module to your Terraform project, with the location of this release as `source`:

```hcl
module "s3_get_objects" {
  source = "s3::https://s3.eu-west-1.amazonaws.com/example-releases/aws-s3-get-objects/1.2.3/aws-s3-get-objects-1.2.3.zip"

  architecture = "arm64"
  publish      = true
}
```

Then run `terraform init`, which downloads and unpacks the release. With `s3::`, it needs AWS
credentials with `s3:GetObject` on the file. Leave `s3::` out when the file is readable without
credentials.

The module selects the binary for `architecture`, which is `x86_64` by default. All options are
described in `variables.tf`, and all outputs in `outputs.tf`.

The module zips the binary while planning, so run plan and apply in the same working directory.

### Permissions

The module's role may only write its own logs. Allow it to read your bucket:

```hcl
resource "aws_iam_role_policy" "s3" {
  name = "s3"
  role = module.s3_get_objects.role_name

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Effect    = "Allow"
        Action    = "s3:ListBucket"
        Resource  = "arn:aws:s3:::example-bucket"
        Condition = { StringEquals = { "s3:prefix" = "some/prefix/path/" } }
      },
      {
        Effect   = "Allow"
        Action   = "s3:GetObject"
        Resource = "arn:aws:s3:::example-bucket/some/prefix/path/*"
      },
    ]
  })
}
```

And allow API Gateway to invoke the function. The `qualifier` is required when `publish` is
`true`, and has no effect otherwise:

```hcl
resource "aws_lambda_permission" "api_gateway" {
  action        = "lambda:InvokeFunction"
  function_name = module.s3_get_objects.function_name
  qualifier     = module.s3_get_objects.alias_name
  principal     = "apigateway.amazonaws.com"
  source_arn    = "${aws_api_gateway_rest_api.this.execution_arn}/*/*"
}
```

Use `module.s3_get_objects.invoke_arn` as the `uri` of the API Gateway integration. The request,
the response and a complete API Gateway example are described in the README of the repository.

### Upgrade

Change the version in the `source` URL, where it appears twice, and run `terraform init` again.
