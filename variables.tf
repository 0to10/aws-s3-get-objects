variable "binary_path" {
  description = "Path to a binary of your own, named bootstrap and built for the architecture. Defaults to bin/<architecture>/bootstrap in the module's folder."
  type        = string
  default     = null
}

variable "function_name" {
  description = "Name of the function, its role and its log group."
  type        = string
  default     = "s3-get-objects"
}

variable "architecture" {
  description = "Architecture the function runs on, x86_64 or arm64. The binary must be built for it."
  type        = string
  default     = "x86_64"

  validation {
    condition     = contains(["x86_64", "arm64"], var.architecture)
    error_message = "The architecture must be x86_64 or arm64."
  }
}

variable "publish" {
  description = "Publishes a version on every change and points the alias live at it."
  type        = bool
  default     = false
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
