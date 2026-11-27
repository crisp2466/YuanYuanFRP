param(
    [ValidateSet('Add', 'Remove')][string]$Mode = 'Add',
    [Parameter(Mandatory = $true)][string]$TargetPath,
    [switch]$Elevated
)

$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($TargetPath)) { exit 2 }

if (-not $Elevated) {
    # Re-launch the same script through UAC. Declining the prompt is not an
    # error for the caller: it only means the exclusion is left untouched.
    try {
        $powerShell = Join-Path $PSHOME 'powershell.exe'
        $arguments = @(
            '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass',
            '-File', ('"{0}"' -f $PSCommandPath),
            '-Mode', $Mode,
            '-TargetPath', ('"{0}"' -f $TargetPath),
            '-Elevated'
        )
        $process = Start-Process -FilePath $powerShell -ArgumentList $arguments -Verb RunAs -Wait -PassThru -WindowStyle Hidden
        exit $process.ExitCode
    } catch {
        exit 1
    }
}

if ($Mode -eq 'Add') {
    try {
        Add-MpPreference -ExclusionPath $TargetPath -ErrorAction Stop
        exit 0
    } catch {
        exit 2
    }
}

try {
    Remove-MpPreference -ExclusionPath $TargetPath -ErrorAction Stop
} catch {
    # Not present, or removal failed: nothing else to do.
}
exit 0