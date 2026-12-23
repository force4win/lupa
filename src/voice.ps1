$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$type = [System.Speech.Recognition.SpeechRecognitionEngine]
$info = $type::InstalledRecognizers() | Where-Object { $_.Culture.TwoLetterISOLanguageName -eq 'es' } | Select-Object -First 1
if (!$info) { throw 'Instale un reconocedor de voz de escritorio en espanol.' }
$engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine($info)
try {
    $phrase = 'activar modo muestreo'
    $builder = New-Object System.Speech.Recognition.GrammarBuilder
    $builder.Culture = $info.Culture
    $builder.Append($phrase)
    $engine.LoadGrammar((New-Object System.Speech.Recognition.Grammar($builder)))
    $engine.SetInputToDefaultAudioDevice()
    while ($true) {
        $r = $engine.Recognize([TimeSpan]::FromSeconds(4))
        if ($r -and $r.Confidence -ge 0.75) {
            $words = ($r.Text.Normalize([Text.NormalizationForm]::FormD) -replace '\p{Mn}', '').Trim().ToLowerInvariant()
            if ($words -eq $phrase) { [Console]::WriteLine('sample') }
        }
    }
} finally { $engine.Dispose() }
