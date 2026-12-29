# Dùng thiết bị USB của máy khác trên máy này.
# Mở từ chương trình 32-bit thì Program Files và registry bị chuyển sang nhánh x86: chạy lại bằng bản 64-bit.
if (-not [Environment]::Is64BitProcess) {
    & "$env:windir\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath
    return
}
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
try {
    if ([Environment]::OSVersion.Version.Build -lt 18362) { throw 'Windows quá cũ, driver cần Windows 10 1903 (18362) trở lên' }
    if (-not (Test-Path "$env:ProgramFiles\USBip\usbip.exe")) {
        $setup = Join-Path $PSScriptRoot 'USBip-0.9.8.1-x64.exe'
        if ((Get-FileHash $setup -Algorithm SHA256).Hash -ne '38CAD6D4432B52D5BB9409D9AD03B72FDFFC4ADA4CD3A48FBECA1A2752A8518A') { throw 'File cài driver không đúng bản gốc, hãy chép lại gói' }
        Write-Host 'Máy này chưa có driver usbip-win2. Bộ cài sẽ mở ra; cài xong thì chạy lại may-nhan.cmd.' -ForegroundColor Yellow
        if ((Read-Host 'Gõ CAI để cài, phím khác để thôi') -ceq 'CAI') { Start-Process $setup -Verb RunAs -Wait }
        return
    }
    # Mã dài hơn giới hạn dán của một số cửa sổ dòng lệnh, nên ưu tiên đọc từ file.
    $file = Join-Path $PSScriptRoot 'ma.txt'
    $code = if (Test-Path $file) { Write-Host 'Dùng mã trong ma.txt'; (Get-Content $file -Raw).Trim() } else { (Read-Host 'Dán mã').Trim() }
    Write-Host 'Cắm xong thì thiết bị hiện trong Windows như cắm thật. Nhấn Ctrl+C để rút.' -ForegroundColor Green
    & (Join-Path $PSScriptRoot 'usb-share.exe') use $code
}
catch { Write-Host "Lỗi: $($_.Exception.Message)" -ForegroundColor Red }
Read-Host 'Nhấn Enter để đóng' | Out-Null
