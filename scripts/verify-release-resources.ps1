[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$projectRoot = Split-Path -Parent $PSScriptRoot
$modelRoot = Join-Path $projectRoot 'src-tauri\resources\models'
$placesRoot = Join-Path $modelRoot 'places365-resnet18'
$siglipRoot = Join-Path $modelRoot 'siglip2-base-patch16-224'
$subjectRoot = Join-Path $modelRoot 'subject-yolo11l'
$faceRoot = Join-Path $modelRoot 'subject-yunet'
$runtimeRoot = Join-Path $projectRoot 'src-tauri\resources\runtime'
$required = @(
    @{ Path = (Join-Path $placesRoot 'resnet18_places365.onnx'); Sha256 = '3c3cd0d42693e2957fcaa0bc365ce78e169a2e1162356742adfbd11077e8f7bf' },
    @{ Path = (Join-Path $placesRoot 'categories_places365.txt'); Sha256 = '2affba635eb657e7ca95f4e6cc69bd9fac29ef4c32aeb83cafdfcd06ec6a1ea6' },
    @{ Path = (Join-Path $placesRoot 'IO_places365.txt'); Sha256 = '0a65ceb7264413a15bb069a87be7ecf9ebb572a6803d48de2827a1d25fe287ba' },
    @{ Path = (Join-Path $siglipRoot 'model_int8.onnx'); Sha256 = 'bfe28fe2ccdb685874586648035ea349593e487ce33bd0939b28813681a8f167' },
    @{ Path = (Join-Path $siglipRoot 'tokenizer.json'); Sha256 = 'cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322' },
    @{ Path = (Join-Path $subjectRoot 'yolo11l_640.onnx'); Sha256 = 'bbda00a6837332d5a747c0b70e0fec67bedea299b526dccb7489aa37b99159b5' },
    @{ Path = (Join-Path $subjectRoot 'coco80.txt'); Sha256 = 'bd17f1ee35d5f3c862a4894605855abbb9dda4b0621fdb0ac4c2c8c7bb7e730a' },
    @{ Path = (Join-Path $faceRoot 'face_detection_yunet_2023mar.onnx'); Sha256 = '8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4' },
    @{ Path = (Join-Path $runtimeRoot 'onnxruntime.dll'); Sha256 = '03bd80df147fcbbec55fea8bc6f7bdd02b84878992adb04f6ddca03cd5342fad' },
    @{ Path = (Join-Path $runtimeRoot 'onnxruntime_providers_shared.dll'); Sha256 = '534b5ebdd6d78aae96b33cfc9b44444e4b424645417f0b58faebae2c004d5982' },
    @{ Path = (Join-Path $placesRoot 'PLACES365-LICENSE.txt'); Sha256 = $null },
    @{ Path = (Join-Path $placesRoot 'MODEL-SOURCE.md'); Sha256 = $null },
    @{ Path = (Join-Path $siglipRoot 'config.json'); Sha256 = $null },
    @{ Path = (Join-Path $siglipRoot 'preprocessor_config.json'); Sha256 = $null },
    @{ Path = (Join-Path $siglipRoot 'tokenizer_config.json'); Sha256 = $null },
    @{ Path = (Join-Path $siglipRoot 'special_tokens_map.json'); Sha256 = $null },
    @{ Path = (Join-Path $siglipRoot 'MODEL-SOURCE.md'); Sha256 = $null },
    @{ Path = (Join-Path $subjectRoot 'MODEL-SOURCE.md'); Sha256 = $null },
    @{ Path = (Join-Path $faceRoot 'MODEL-SOURCE.md'); Sha256 = $null },
    @{ Path = (Join-Path $runtimeRoot 'ONNXRUNTIME-LICENSE.txt'); Sha256 = $null },
    @{ Path = (Join-Path $runtimeRoot 'ONNXRUNTIME-THIRD-PARTY-NOTICES.txt'); Sha256 = $null },
    @{ Path = (Join-Path $runtimeRoot 'RUNTIME-SOURCE.md'); Sha256 = $null }
)

foreach ($resource in $required) {
    if (-not (Test-Path -LiteralPath $resource.Path -PathType Leaf)) {
        throw "Required release resource is missing: $($resource.Path)"
    }
    $item = Get-Item -LiteralPath $resource.Path
    $hash = Get-FileHash -Algorithm SHA256 -LiteralPath $resource.Path
    if ($resource.Sha256 -and $hash.Hash -ne $resource.Sha256) {
        throw "Release resource hash mismatch: $($resource.Path)"
    }
    $relativePath = $resource.Path.Substring($projectRoot.Length).TrimStart([IO.Path]::DirectorySeparatorChar)
    [pscustomobject]@{
        RelativePath = $relativePath
        Bytes        = $item.Length
        Sha256       = $hash.Hash.ToLowerInvariant()
    }
}
