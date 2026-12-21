param([string]$exe, [int]$runs = 5)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
"@
function Painted($h) {
  $r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
  $w = $r.R - $r.L - 40; if ($w -le 0) { return $false }
  $bmp = New-Object Drawing.Bitmap $w, 1
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.L + 20, $r.T + 60, 0, 0, $bmp.Size)
  $colors = @{}; for ($x = 0; $x -lt $w; $x += 4) { $colors[$bmp.GetPixel($x, 0).ToArgb()] = 1 }
  $g.Dispose(); $bmp.Dispose()
  return $colors.Count -ge 4
}
for ($i = 0; $i -lt $runs; $i++) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process $exe -PassThru
  $visible = $null; $painted = $null
  while ($sw.ElapsedMilliseconds -lt 15000 -and -not $painted) {
    $p.Refresh(); $h = $p.MainWindowHandle
    if ($h -ne 0 -and [W]::IsWindowVisible($h)) {
      if (-not $visible) { $visible = $sw.ElapsedMilliseconds }
      if (Painted $h) { $painted = $sw.ElapsedMilliseconds }
    }
    Start-Sleep -Milliseconds 10
  }
  Start-Sleep -Milliseconds 1500
  $p.Refresh()
  $children = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)" -EA 0
  $childMb = 0; foreach ($c in $children) { $childMb += [int]($c.PrivatePageCount / 1MB) }
  $desc = Get-CimInstance Win32_Process -EA 0 | Where-Object { $_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -like '*shotmark*' }
  $wvMb = 0; foreach ($c in $desc) { $wvMb += [int]($c.PrivatePageCount / 1MB) }
  Write-Output ("visible={0}ms painted={1}ms private={2}MB webview={3}MB" -f $visible, $painted, [int]($p.PrivateMemorySize64 / 1MB), $wvMb)
  Stop-Process -Id $p.Id -Force
  foreach ($c in $desc) { Stop-Process -Id $c.ProcessId -Force -EA 0 }
  Start-Sleep -Milliseconds 1000
}
