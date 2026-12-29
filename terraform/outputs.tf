output "invoke_arn" {
  description = "ARN to use as the uri of an API Gateway integration."
  value       = aws_lambda_function.this.invoke_arn
}

output "function_arn" {
  description = "ARN of the function."
  value       = aws_lambda_function.this.arn
}

output "function_name" {
  description = "Name of the function."
  value       = aws_lambda_function.this.function_name
}

output "role_name" {
  description = "Name of the function's role, for attaching the S3 permissions."
  value       = aws_iam_role.this.name
}
