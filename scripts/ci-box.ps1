# For the CI on Windows: a window with one field, which has focus. What is typed in it is written
# to the file it is given, for as long as it is open.
param([string]$File)
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object System.Windows.Forms.Form -Property @{ Text = 'A field'; TopMost = $true; Width = 700; Height = 200 }
$box = New-Object System.Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = 'Fill' }
$form.Controls.Add($box)
$box.Add_TextChanged({ [System.IO.File]::WriteAllText($File, $box.Text) })
$form.Add_Shown({ $form.Activate(); $box.Focus() })
[void]$form.ShowDialog()
