# The providers are mocked, so these tests need no AWS account and no compiled binary.
mock_provider "archive" {}

mock_provider "aws" {
  mock_resource "aws_cloudwatch_log_group" {
    defaults = {
      arn = "arn:aws:logs:eu-west-1:000000000000:log-group:example"
    }
  }

  mock_resource "aws_iam_role" {
    defaults = {
      arn = "arn:aws:iam::000000000000:role/example"
    }
  }
}

run "uses_the_defaults" {
  command = plan

  assert {
    condition     = endswith(data.archive_file.package.source_file, "/target/x86_64-unknown-linux-musl/release/bootstrap")
    error_message = "The binary should default to the build output in the module's folder."
  }

  assert {
    condition     = aws_lambda_function.this.function_name == "s3-get-objects"
    error_message = "The function should be named s3-get-objects."
  }

  assert {
    condition     = aws_lambda_function.this.memory_size == 256 && aws_lambda_function.this.timeout == 10
    error_message = "The function should default to 256 MB and 10 seconds."
  }

  assert {
    condition     = aws_cloudwatch_log_group.this.retention_in_days == 30
    error_message = "The logs should be kept for 30 days."
  }
}

run "matches_the_binary" {
  command = plan

  assert {
    condition     = aws_lambda_function.this.runtime == "provided.al2023" && aws_lambda_function.this.handler == "bootstrap"
    error_message = "The function should run the bootstrap binary on the custom runtime."
  }

  assert {
    condition     = aws_lambda_function.this.architectures[0] == "x86_64"
    error_message = "The architecture should match the build target."
  }
}

run "applies_the_options" {
  command = plan

  variables {
    binary_path        = "/builds/bootstrap"
    function_name      = "example"
    memory_size        = 512
    timeout            = 20
    log_retention_days = 7
    tags               = { team = "example" }
  }

  assert {
    condition     = data.archive_file.package.source_file == "/builds/bootstrap"
    error_message = "binary_path should replace the default binary."
  }

  assert {
    condition     = aws_lambda_function.this.function_name == "example" && aws_iam_role.this.name == "example"
    error_message = "function_name should name the function and its role."
  }

  assert {
    condition     = aws_cloudwatch_log_group.this.name == "/aws/lambda/example"
    error_message = "The log group should be the one Lambda writes to."
  }

  assert {
    condition     = aws_lambda_function.this.memory_size == 512 && aws_lambda_function.this.timeout == 20
    error_message = "memory_size and timeout should reach the function."
  }

  assert {
    condition     = aws_cloudwatch_log_group.this.retention_in_days == 7
    error_message = "log_retention_days should reach the log group."
  }

  assert {
    condition = alltrue([
      for tags in [aws_lambda_function.this.tags, aws_iam_role.this.tags, aws_cloudwatch_log_group.this.tags] :
      tags["team"] == "example"
    ])
    error_message = "The tags should reach the function, its role and its log group."
  }
}

run "may_only_write_to_its_own_logs" {
  assert {
    condition     = length(jsondecode(aws_iam_role_policy.logs.policy).Statement) == 1
    error_message = "The role should have no permissions besides logging."
  }

  assert {
    condition     = jsondecode(aws_iam_role_policy.logs.policy).Statement[0].Resource == "${aws_cloudwatch_log_group.this.arn}:*"
    error_message = "The role should only write to the function's log group."
  }

  assert {
    condition     = output.function_name == "s3-get-objects" && output.role_name == "s3-get-objects"
    error_message = "The outputs should name the function and its role."
  }
}

run "runs_on_arm64_on_request" {
  command = plan

  variables {
    architecture = "arm64"
  }

  assert {
    condition     = aws_lambda_function.this.architectures[0] == "arm64"
    error_message = "architecture should reach the function."
  }

  assert {
    condition     = endswith(data.archive_file.package.source_file, "/target/aarch64-unknown-linux-musl/release/bootstrap")
    error_message = "The default binary should be the one built for the architecture."
  }
}

run "rejects_an_unknown_architecture" {
  command = plan

  variables {
    architecture = "riscv64"
  }

  expect_failures = [var.architecture]
}

run "does_not_publish_by_default" {
  assert {
    condition     = !aws_lambda_function.this.publish && length(aws_lambda_alias.live) == 0
    error_message = "No version or alias should be created by default."
  }

  assert {
    condition     = output.invoke_arn == aws_lambda_function.this.invoke_arn && output.alias_name == null
    error_message = "The outputs should point at the function itself."
  }
}

run "publishes_a_version_behind_an_alias" {
  variables {
    publish = true
  }

  assert {
    condition     = aws_lambda_function.this.publish && aws_lambda_alias.live[0].function_version == aws_lambda_function.this.version
    error_message = "The alias should point at the published version."
  }

  assert {
    condition     = output.invoke_arn == aws_lambda_alias.live[0].invoke_arn && output.alias_name == "live"
    error_message = "The outputs should point at the alias."
  }

  assert {
    condition     = output.version == aws_lambda_function.this.version
    error_message = "The published version should be an output."
  }
}
