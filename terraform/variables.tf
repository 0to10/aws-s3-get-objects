variable "binary_path" {
  description = "Path to the built binary; the file must be named bootstrap."
  type        = string
}

variable "bucket_name" {
  description = "Bucket the function may read from."
  type        = string
}

variable "object_key_patterns" {
  description = "Keys and prefixes the function may read; * matches any characters."
  type        = list(string)
  default     = ["*"]
}

variable "api_gateway_execution_arns" {
  description = "Execution ARNs of the REST APIs that may invoke the function."
  type        = list(string)
  default     = []
}

variable "function_name" {
  description = "Name of the function, its role and its log group."
  type        = string
  default     = "s3-get-objects"
}

variable "memory_size" {
  description = "Memory in MB. Lambda assigns CPU in proportion to it."
  type        = number
  default     = 256
}

variable "timeout" {
  description = "Time in seconds the function may run."
  type        = number
  default     = 10
}

variable "log_retention_days" {
  description = "Number of days the logs are kept."
  type        = number
  default     = 30
}

variable "tags" {
  description = "Tags for every resource that supports them."
  type        = map(string)
  default     = {}
}
