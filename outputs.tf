output "invoke_arn" {
  description = "ARN to use as the uri of an API Gateway integration. Points at the alias when publish is true."
  value       = var.publish ? aws_lambda_alias.live[0].invoke_arn : aws_lambda_function.this.invoke_arn
}

output "function_arn" {
  description = "ARN of the function."
  value       = aws_lambda_function.this.arn
}

output "function_name" {
  description = "Name of the function."
  value       = aws_lambda_function.this.function_name
}

output "version" {
  description = "Latest published version of the function, or $LATEST when publish is false."
  value       = aws_lambda_function.this.version
}

output "alias_name" {
  description = "Name of the alias, for the qualifier of the invoke permission. Null when publish is false."
  value       = var.publish ? aws_lambda_alias.live[0].name : null
}

output "role_name" {
  description = "Name of the function's role, for attaching the S3 permissions."
  value       = aws_iam_role.this.name
}
