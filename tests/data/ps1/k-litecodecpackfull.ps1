$packageName = 'k-litecodecpackfull'
$installerType = 'exe'
$url = 'https://files3.codecguide.com/K-Lite_Codec_Pack_2030_Full.exe'
$silentArgs = '/VERYSILENT /NORESTART'
                                          
$checksum      = '6F1A1FCC976E021E261ED61AC32C8F1C504C8A95D54BA26D3F4D0F05BF5379E6'
$checksumType  = 'sha256'
  
Install-ChocolateyPackage "$packageName" "$installerType" "$silentArgs" "$url"  -Checksum "$checksum" -ChecksumType "$checksumType"