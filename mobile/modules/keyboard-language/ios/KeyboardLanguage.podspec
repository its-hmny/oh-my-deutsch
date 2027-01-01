Pod::Spec.new do |s|
  s.name           = 'KeyboardLanguage'
  s.version        = '1.0.0'
  s.summary        = 'Asks for the keyboard in the language of an answer field'
  s.description    = 'Asks for the keyboard in the language of an answer field'
  s.author         = ''
  s.homepage       = 'https://docs.expo.dev/modules/'
  s.platforms      = {
    :ios => '16.4'
  }
  s.source         = { git: '' }
  s.swift_version  = '5.9'
  s.static_framework = true

  s.dependency 'ExpoModulesCore'

  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES'
  }

  s.source_files = "**/*.{h,m,mm,swift}"
end
