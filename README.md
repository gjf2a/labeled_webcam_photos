# labeled_webcam_photos

ROS2 nodes for simple computer vision for my robotics course.

## Set up for testing on WSL

Do all of the setup in PowerShell with Administrative Privileges
1. Find BUSID for the webcam by invoking `usbipd list`. (On my machine it is 1-6.)
2. Bind the device using `usbipd bind --busid 1-6` (or whatever the BUSID is).
3. Attach it to WSL using `usbipd attach --wsl --busid 1-6`
4. When finished, detach it using `usbipd detach --busid 1-6`
