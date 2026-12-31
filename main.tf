locals {
  build_targets = {
    x86_64 = "x86_64-unknown-linux-musl"
    arm64  = "aarch64-unknown-linux-musl"
  }
}

data "archive_file" "package" {
  type             = "zip"
  output_path      = "${path.root}/.terraform/${var.function_name}.zip"
  output_file_mode = "0755"

  source_file = coalesce(
    var.binary_path,
    "${path.module}/target/${local.build_targets[var.architecture]}/release/bootstrap",
  )
}

resource "aws_lambda_function" "this" {
  function_name    = var.function_name
  role             = aws_iam_role.this.arn
  filename         = data.archive_file.package.output_path
  source_code_hash = data.archive_file.package.output_base64sha256
  runtime          = "provided.al2023"
  handler          = "bootstrap"
  architectures    = [var.architecture]
  memory_size      = var.memory_size
  timeout          = var.timeout
  publish          = var.publish
  tags             = var.tags

  # Without the log group in place first, Lambda creates one that never expires.
  depends_on = [
    aws_cloudwatch_log_group.this,
    aws_iam_role_policy.logs,
  ]
}

resource "aws_lambda_alias" "live" {
  count = var.publish ? 1 : 0

  name             = "live"
  function_name    = aws_lambda_function.this.function_name
  function_version = aws_lambda_function.this.version
}

resource "aws_cloudwatch_log_group" "this" {
  name              = "/aws/lambda/${var.function_name}"
  retention_in_days = var.log_retention_days
  tags              = var.tags
}
