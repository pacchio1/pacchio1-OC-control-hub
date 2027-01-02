CREATE TABLE session_v2(id TEXT PRIMARY KEY, parent_id, title, directory, model, agent,
    time_updated, time_busy, time_idle, time_suspended, time_archived, idle_outcome);
INSERT INTO session_v2 VALUES
    ('main',NULL,'Filtro','/repo','{"providerID":"opencode","id":"demo"}','build',5000,2000,3000,NULL,NULL,'succeeded'),
    ('child','main','Verifica','/repo',NULL,'explore',4800,1000,2000,NULL,NULL,'failed'),
    ('other',NULL,'Estranea','/other',NULL,NULL,3000,0,0,NULL,NULL,NULL),
    ('hidden',NULL,'OC Router · Riassunto','/tmp',NULL,'plan',5000,0,0,NULL,1,NULL);
CREATE TABLE session_message(id,session_id,seq,type,time_created,data);
INSERT INTO session_message VALUES
    (1,'main',1,'user',1000,'{"text":"Filtra per data"}'),
    (2,'main',2,'assistant',2000,'{"model":{"providerID":"opencode","modelID":"primary"},"tokens":{"input":1000,"output":210,"reasoning":8,"cache":{"read":42}},"cost":0.1}'),
    (3,'child',1,'assistant',2100,'{"model":{"providerID":"opencode","id":"cheap-free"},"tokens":{"input":500,"output":15,"reasoning":1,"cache":{"write":5}},"cost":0}'),
    (4,'other',1,'user',3000,'{"text":"Escluso"}');
CREATE TABLE session_part(message_id,ordinal,type,data,time_updated);
INSERT INTO session_part VALUES
    (2,1,'text','{"text":"Uso UTC per confrontare le date"}',2000),
    (2,2,'reasoning','{"text":"Escluso"}',2200),
    (3,1,'tool','{"name":"bash","state":{"input":{"description":"Test UTC"},"status":"error","content":"Escluso"}}',3000),
    (3,0,'tool','{"name":"write","state":{"input":{"filePath":"src/test.rs","content":"Escluso"},"status":"completed","output":"Escluso"}}',2500);
