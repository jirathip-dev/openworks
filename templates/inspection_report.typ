#set document(title: "Inspection " + data.number)
= Inspection #data.number
#data.template, version #data.template_version \
#data.site #data.address #data.job \
Inspector: #data.inspector \
#data.status, started #data.started \
Flagged: #data.flagged

#for item in data.items [
  *#(item.line). #item.label*: #item.answer \
  #if item.guidance != "" [_#(item.guidance)_ \ ]
  #for note in item.notes [Note: #note.note \ ]
  #for flag in item.flags [Flagged: #flag.flag \ ]
  #for photo in item.photos [
    Photo: #photo.photo \
    #for mark in photo.marks [#h(1em) #mark.mark \ ]
    #for key in photo.key [#h(1em) #emph[Marked by: #key.authors] \ ]
  ]
]

#for signed in data.signed [Signed #signed.at: #signed.signature]
