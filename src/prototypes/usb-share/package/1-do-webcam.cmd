@echo off
chcp 65001 >nul
echo Camera sẽ bật khoảng 20 giây để đếm khung hình. Không xem, không lưu ảnh.
pause
"%~dp0usb-share.exe" webcam
pause
